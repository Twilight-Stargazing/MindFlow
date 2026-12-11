# Cap nhat latest.json (version + url + sha256) tu bo cai vua build; giu nguyen "notes" neu da co.
param([Parameter(Mandatory=$true)][string]$Version)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$setup = Join-Path $root ('dist\MindFlow-Setup-' + $Version + '.exe')
if (-not (Test-Path $setup)) { Write-Error "Khong thay bo cai: $setup"; exit 1 }

$utf8 = New-Object System.Text.UTF8Encoding($false)
$latestPath = Join-Path $root 'latest.json'
if (Test-Path $latestPath) {
    $obj = [System.IO.File]::ReadAllText($latestPath, $utf8) | ConvertFrom-Json
} else {
    $obj = [pscustomobject]@{ version = ''; url = ''; notes = 'Doc ghi chu o muc Releases cua repo'; sha256 = '' }
}
$obj.version = $Version
$obj.url = 'https://github.com/Twilight-Stargazing/MindFlow/releases/download/v' + $Version + '/MindFlow-Setup-' + $Version + '.exe'
$obj.sha256 = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()

[System.IO.File]::WriteAllText($latestPath, ($obj | ConvertTo-Json -Compress), $utf8)
Write-Output ('latest.json -> version ' + $Version + ' sha256 ' + $obj.sha256)
