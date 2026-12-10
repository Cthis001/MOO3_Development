# Run one Ghidra script headless against the analysed moo3.exe project.
# Example: .\run_script.ps1 -Script Decomp.java -ScriptArgs @("$Work\out\x.c", "4d2390")
param(
    [Parameter(Mandatory)] [string]$Script,
    [string[]]$ScriptArgs = @(),
    [string]$Work = "$env:USERPROFILE\MOO3_RE",          # workspace OUTSIDE the repo
    [string]$Ghidra = 'C:\Tools\ghidra_12.2_PUBLIC',
    [string]$Jdk = 'C:\Tools\jdk-25.0.5.1+2',             # Ghidra 12.x needs Java 25+
    [switch]$Write                                        # save changes to the project
)
# Keep Ghidra's settings out of AppData: in the packaged Claude app AppData is virtualised,
# which breaks Ghidra's OSGi cache ("The data file must be inside the data dir").
$env:XDG_CONFIG_HOME = 'C:\Tools\ghidra_home\config'
$env:XDG_CACHE_HOME = 'C:\Tools\ghidra_home\cache'
$env:JAVA_HOME = $Jdk; $env:PATH = "$Jdk\bin;$env:PATH"
$mode = if ($Write) { @() } else { @('-readOnly') }
$scripts = $PSScriptRoot
& "$Ghidra\support\analyzeHeadless.bat" "$Work\ghidra" 'moo3' -process 'moo3.exe' -noanalysis @mode `
    -scriptPath $scripts -postScript $Script @ScriptArgs *> "$Work\out\run_$Script.log"
Get-Content "$Work\out\run_$Script.log" | Select-String -Pattern 'ERROR|Exception|REPORT' | Select-Object -First 10
