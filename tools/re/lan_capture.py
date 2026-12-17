# Reads a packet capture of the original's LAN game (port 25711) and prints
# what went over the wire: discovery packets, each TCP stream's events, and
# every player's orders after undoing the XOR key and zlib.
# Usage: python lan_capture.py capture.pcap [slot,turn]
#   The capture is a classic pcap file (tcpdump -w), Ethernet, Linux "any"
#   (SLL or SLL2) or raw IP. With slot,turn it also lists that buffer's orders.
# Output stays in the RE workspace; nothing from the capture belongs in git.
import collections
import struct
import sys
import zlib

PORT = 25711


def packets(path):
    d = open(path, 'rb').read()
    link = struct.unpack('<I', d[20:24])[0]
    skip = {1: 14, 113: 16, 276: 20, 101: 0}.get(link)
    if skip is None:
        sys.exit('unknown link type %d' % link)
    o = 24
    while o + 16 <= len(d):
        sec, usec, cap, _ = struct.unpack('<IIII', d[o:o + 16])
        frame = d[o + 16:o + 16 + cap]
        o += 16 + cap
        ip = frame[skip:]
        if not ip or ip[0] >> 4 != 4:
            continue
        ihl = (ip[0] & 15) * 4
        total = struct.unpack('>H', ip[2:4])[0]
        src = '.'.join(map(str, ip[12:16]))
        dst = '.'.join(map(str, ip[16:20]))
        seg = ip[ihl:total]
        t = sec + usec / 1e6
        if ip[9] == 6:
            sp, dp, seq = struct.unpack('>HHI', seg[:8])
            yield t, 'tcp', src, sp, dst, dp, seq, seg[(seg[12] >> 4) * 4:]
        elif ip[9] == 17:
            sp, dp = struct.unpack('>HH', seg[:4])
            yield t, 'udp', src, sp, dst, dp, 0, seg[8:]


def streams(pkts):
    """Each direction's TCP bytes, in sequence order."""
    parts = collections.defaultdict(dict)
    for _, proto, src, sp, dst, dp, seq, pay in pkts:
        if proto == 'tcp' and pay and PORT in (sp, dp):
            parts[(src, dst)].setdefault(seq, pay)
    out = {}
    for key, segs in parts.items():
        buf = b''
        base = min(segs)
        for seq in sorted(segs):
            at = seq - base
            pay = segs[seq]
            if at + len(pay) > len(buf):
                buf = buf[:at] + pay if at <= len(buf) else buf + bytes(at - len(buf)) + pay
        out[key] = buf
    return out


def events(buf):
    """Frames are a big-endian length (not counting itself), then an event:
    its 8-byte tag (bytes reversed), a count, that many 16-bit player ids
    (sender first), then the event's own fields."""
    o = 0
    while o + 12 <= len(buf):
        n = struct.unpack('>I', buf[o:o + 4])[0] + 4
        tag = buf[o + 4:o + 12][::-1].decode('latin1')
        body = buf[o + 12:o + n]
        o += n
        k = body[0]
        ids = struct.unpack('>%dH' % k, body[1:1 + 2 * k])
        yield tag, ids, body[1 + 2 * k:]


def orders(data):
    """A decrypted, inflated command buffer: `tAICommand` events back to back."""
    i = 0
    while i < len(data):
        tag = data[i:i + 8][::-1].decode('latin1')
        k = data[i + 8]
        i += 9 + 2 * k
        target, second, flag, kind = struct.unpack('>IIBI', data[i:i + 13])
        i += 13
        extra = None
        if tag[0] == 'B':
            args = struct.unpack('>3q', data[i:i + 24])
            n = struct.unpack('>I', data[i + 24:i + 28])[0]
            extra = data[i + 28:i + 28 + n]
            i += 28 + n
        else:
            n = int(tag[0])
            args = struct.unpack('>%dq' % n, data[i:i + 8 * n])
            i += 8 * n
        yield tag, target, second, flag, kind, args, extra


def main():
    pkts = list(packets(sys.argv[1]))
    udp = collections.Counter()
    for _, proto, src, sp, dst, dp, _, pay in pkts:
        if proto == 'udp' and PORT in (sp, dp):
            udp[(src, dst, pay[:1], len(pay))] += 1
    print('UDP (discovery):')
    for (src, dst, first, n), c in sorted(udp.items()):
        print('  %s -> %s  %r x%d, %d bytes' % (src, dst, first, c, n))
    bufs, keys = {}, {}
    for (src, dst), buf in streams(pkts).items():
        tags = collections.Counter()
        for tag, ids, p in events(buf):
            tags[tag] += 1
            slot = p[0] if p else None
            if tag == 'EPCMDBUF':
                turn, raw, size = struct.unpack('>HII', p[1:11])
                bufs[(slot, turn)] = (raw, p[11:11 + size])
            elif tag == 'PCMDBUFK':
                turn, n = struct.unpack('>HI', p[1:7])
                keys[(slot, turn)] = p[7:7 + n]
        print('TCP %s -> %s, %d bytes:' % (src, dst, len(buf)))
        for tag, c in tags.most_common():
            print('  %-8s x%d' % (tag, c))
    print('Command buffers (slot, turn): orders by command type')
    plain = {}
    for key in sorted(bufs):
        raw, data = bufs[key]
        k = keys.get(key)
        if not k:
            print('  %s: no key' % (key,))
            continue
        data = zlib.decompress(bytes(c ^ k[i % len(k)] for i, c in enumerate(data)))
        assert len(data) == raw
        plain[key] = list(orders(data))
        kinds = collections.Counter(o[4] for o in plain[key])
        print('  %s key %s: %s' % (key, k.hex(), dict(sorted(kinds.items()))))
    if len(sys.argv) > 2:
        key = tuple(int(x) for x in sys.argv[2].split(','))
        for tag, target, second, flag, kind, args, extra in plain[key]:
            print('  %s %08x %08x %d type %3d %s %s' % (
                tag, target, second, flag, kind, args, extra.hex() if extra else ''))


if __name__ == '__main__':
    main()
