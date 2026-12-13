# fetch_missing.sh for Windows: fetches the thirteen scans still missing, of the four packs
# that were chosen. From the folder of the repository:
#
#     powershell -ExecutionPolicy Bypass -File tools\decks\work\candidates\fetch_missing.ps1
#
# One file at a time, twenty seconds apart, saying who asks, as Commons wants of a script.
# A scan Commons will not give at the width the others have is asked for a size larger, and
# then whole: it is brought to their width when it is restored. A scan already there is not
# asked for again, so the script can be stopped and run again.
Set-Location -LiteralPath $PSScriptRoot
if (-not (Get-Command curl.exe -ErrorAction SilentlyContinue)) {
    Write-Host 'curl.exe was not found: Windows 10 and 11 come with it'
    exit 1
}
$agent = 'escova15-deck-bot/1.0 (https://github.com/allansomensi/escova15) curl'
$base = 'https://upload.wikimedia.org/wikipedia/commons'
$failed = 0

# each scan is the folder Commons keeps the file in and its number in the pack
$packs = @(
    @{
        dir = 'italian_bologna'; count = 80
        name = 'Jeu_de_cartes_%C3%A0_enseignes_italiennes_-_estampe_-_btv1b10535064z_'
        scans = @('a/ab 09', '5/53 49', '4/47 53')
    },
    @{
        dir = 'spanish_burgos'; count = 80
        name = 'Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b105326557_'
        scans = @('c/c1 07')
    },
    @{
        dir = 'spanish_cadiz_1901'; count = 96
        name = 'Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b10532663r_'
        scans = @('e/e7 53', 'c/c3 61', '8/87 73')
    },
    @{
        dir = 'spanish_igualada'; count = 80
        name = 'Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b10532654s_'
        scans = @('4/41 35', 'f/f1 37', '6/68 39', '5/50 47', '8/8d 69', '0/0d 71')
    }
)

# whether the file is there and larger than so many bytes
function Test-Scan([string]$path, [int]$bytes) {
    return (Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path).Length -gt $bytes)
}

foreach ($pack in $packs) {
    foreach ($scan in $pack.scans) {
        $folder, $number = $scan.Split(' ')
        $out = Join-Path $pack.dir ($number + '.jpg')
        if (Test-Scan $out 0) {
            continue
        }
        $file = $pack.name + '%28' + $number + '_of_' + $pack.count + '%29.jpg'
        $urls = @(
            ($base + '/thumb/' + $folder + '/' + $file + '/960px-' + $file),
            ($base + '/thumb/' + $folder + '/' + $file + '/1280px-' + $file),
            ($base + '/' + $folder + '/' + $file)
        )
        $got = $false
        foreach ($url in $urls) {
            & curl.exe -sS -f --retry 2 --max-time 300 -A $agent -o $out $url
            if (($LASTEXITCODE -eq 0) -and (Test-Scan $out 20000)) {
                Write-Host ($pack.dir + ' ' + $number)
                $got = $true
                Start-Sleep -Seconds 20
                break
            }
            if (Test-Path -LiteralPath $out) {
                Remove-Item -LiteralPath $out
            }
            Start-Sleep -Seconds 20
        }
        if (-not $got) {
            Write-Host ($pack.dir + ' ' + $number + ': not downloaded')
            $failed = 1
        }
    }
}

exit $failed
