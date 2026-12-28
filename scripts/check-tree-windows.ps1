# Run with pwsh. Exercise the real Processes function using in-memory counters.
# Do not run the sampler entry point or query the local machine.
$ErrorActionPreference = 'Stop'
$problems = $null
$file = (Resolve-Path "$PSScriptRoot/../src/swarm/collect-windows.ps1").Path
$ast = [System.Management.Automation.Language.Parser]::ParseFile($file,[ref]$null,[ref]$problems)
if ($problems.Count) { throw $problems }
$fn = $ast.Find({param($t) $t -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $t.Name -eq 'Processes'},$true)
$body = $fn.Extent.Text.Replace('[Diagnostics.PerformanceCounterCategory]::new("Process").ReadCategory()', '$fixture')
if ($body -eq $fn.Extent.Text) { throw "Process counter fixture needs updating" }
. ([scriptblock]::Create($body))
$cores = 4
$inv = [Globalization.CultureInfo]::InvariantCulture
$clock = [Diagnostics.Stopwatch]::StartNew()
$fixture = @{'ID Process'=@{};'Elapsed Time'=@{};'% Processor Time'=@{_Total=@{Sample=@{TimeStamp100nSec=1000L}}}; 'Working Set'=@{}; 'Creating Process ID'=@{}}
function Set-ProcessCounter ($key, $number, $born, $cpu, $parent) {
   $fixture['ID Process'][$key] = @{InstanceName=$key;RawValue=$number}
   $fixture['Elapsed Time'][$key] = @{RawValue=$born}
   $fixture['% Processor Time'][$key] = @{RawValue=$cpu}
   $fixture['Working Set'][$key] = @{RawValue=65536}
   $fixture['Creating Process ID'][$key] = @{RawValue=$parent}
}
Set-ProcessCounter 'claude' 1 19L 0 0
Set-ProcessCounter 'python#2' 2 20L 100 1
$request = [int][char]'p'
$a = Processes
if (!$a.StartsWith('|P1|') -or !$a.Contains('|2,1,20,-,65536,python')) {throw "initial $a"}
$fixture['% Processor Time']['_Total'].Sample.TimeStamp100nSec += 100
Set-ProcessCounter 'python#2' 2 20L 200 1
$b = Processes
if (!$b.StartsWith('|2,25.00,65536,python') -or !$b.Contains('|2,1,20,25.00,65536,python')) {throw "delta $b"}
$fixture['% Processor Time']['_Total'].Sample.TimeStamp100nSec += 100
Set-ProcessCounter 'python#2' 2 30L 300 1
$c = Processes
if (!$c.Contains('|2,1,30,-,65536,python')) {throw "reuse $c"}
$request = [int][char]'h'
$fixture['% Processor Time']['_Total'].Sample.TimeStamp100nSec += 100
$d = Processes
if ($d.Contains('|P1') -or !$d.Contains('|2,0.00,65536,python')) {throw "regular $d"}
$request = [int][char]'p'
foreach ($i in 3..4099) {Set-ProcessCounter "demo$i" $i 55L 100 2}
$fixture['% Processor Time']['_Total'].Sample.TimeStamp100nSec += 100
$e = Processes
if (!$e.Contains('|P1+|') -or ($e -split '\|P1\+')[1].Split('|').Length -ne 4097) { throw "limit" }
'PowerShell production sampler passed syntax, cold start, parent links, CPU, reused PID, ordinary ranking and partial cap fixtures.'
