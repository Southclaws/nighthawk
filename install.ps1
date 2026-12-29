# irm https://raw.githubusercontent.com/Southclaws/nighthawk/main/install.ps1 | iex
# NIGHTHAWK_VERSION selects a release tag. NIGHTHAWK_INSTALL sets the prefix.

# Keep installer variables and preferences out of the invoking PowerShell session.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) {
        $arch = $env:PROCESSOR_ARCHITECTURE
    }

    if ($env:OS -ne 'Windows_NT' -or $arch -ne 'AMD64') {
        throw 'Nighthawk requires Windows x64. On macOS or Linux use install.sh.'
    }

    $prefix = $env:NIGHTHAWK_INSTALL
    if (-not $prefix) {
        $prefix = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\Nighthawk'
    }

    if ($prefix -notmatch '^(?:[A-Za-z]:[\\/]|\\\\)' -or $prefix.Contains(';')) {
        throw 'NIGHTHAWK_INSTALL must be an absolute Windows path without semicolons.'
    }

    $prefix = [IO.Path]::GetFullPath($prefix)
    $bin = Join-Path $prefix 'bin'
    $target = Join-Path $bin 'nighthawk.exe'
    $share = Join-Path $prefix 'share\nighthawk'
    $releases = 'https://github.com/Southclaws/nighthawk/releases'
    $version = $env:NIGHTHAWK_VERSION
    $tagPattern = 'v[0-9]+\.[0-9]+(?:\.[0-9]+)?'
    $sumsUrl = "$releases/latest/download/SHA256SUMS"
    if ($version) {
        if ($version -cnotmatch "^$tagPattern$") {
            throw 'Expected a release tag such as v1.2.'
        }

        $sumsUrl = "$releases/download/$version/SHA256SUMS"
    }

    $tmp = Join-Path $bin ('.nighthawk-' + [Guid]::NewGuid().ToString('N'))
    $protocol = [Net.ServicePointManager]::SecurityProtocol
    try {
        [Net.ServicePointManager]::SecurityProtocol = $protocol -bor [Net.SecurityProtocolType]::Tls12
        [IO.Directory]::CreateDirectory($tmp) | Out-Null
        $sums = Join-Path $tmp 'SHA256SUMS'
        Invoke-WebRequest -UseBasicParsing -Uri $sumsUrl -OutFile $sums

        # Pin the archive request to the tag in the downloaded checksum list.
        $pattern = '^([0-9a-fA-F]{64})\s+(nighthawk-(' + $tagPattern + ')-windows-x86_64\.zip)$'
        $expected = $null
        foreach ($line in Get-Content -LiteralPath $sums) {
            if ($line -cmatch $pattern) {
                if ($expected) {
                    throw 'Ambiguous release for Windows x64.'
                }

                $expected = $Matches[1]
                $asset = $Matches[2]
                $tag = $Matches[3]
            }
        }

        if (-not $expected) {
            throw 'Missing checksum for Windows x64.'
        }

        if ($version -and $version -cne $tag) {
            throw "Expected $version, found $tag."
        }

        Write-Host "Downloading $asset"
        $zip = Join-Path $tmp $asset
        Invoke-WebRequest -UseBasicParsing -Uri "$releases/download/$tag/$asset" -OutFile $zip
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $expected) {
            throw "Checksum mismatch for $asset."
        }

        Expand-Archive -LiteralPath $zip -DestinationPath $tmp
        $bundle = Join-Path $tmp ([IO.Path]::GetFileNameWithoutExtension($asset))
        $exe = Join-Path $bundle 'nighthawk.exe'
        $reported = & $exe --version
        $number = $tag.Substring(1)
        if ($LASTEXITCODE -ne 0 -or $reported -notin @("nighthawk $number", "nighthawk $number.0")) {
            throw "Downloaded nighthawk.exe failed its version check for $tag."
        }

        $newExe = Join-Path $tmp 'nighthawk.exe'
        [IO.File]::Move($exe, $newExe)
        $data = Join-Path $share $tag
        [IO.Directory]::CreateDirectory($share) | Out-Null
        if (-not (Test-Path -LiteralPath $data)) {
            [IO.Directory]::Move($bundle, $data)
        }

        if ([IO.File]::Exists($target)) {
            [IO.File]::Replace($newExe, $target, (Join-Path $tmp 'previous.exe'))
        } else {
            [IO.File]::Move($newExe, $target)
        }
    } finally {
        [Net.ServicePointManager]::SecurityProtocol = $protocol
        Remove-Item -Recurse -Force -LiteralPath $tmp -ErrorAction SilentlyContinue
    }

    # Update the current shell and future terminals independently.
    foreach ($scope in 'User', 'Process') {
        $current = [Environment]::GetEnvironmentVariable('Path', $scope)
        $entries = foreach ($entry in ($current -split ';')) {
            [Environment]::ExpandEnvironmentVariables($entry.Trim().Trim('"')).TrimEnd('\')
        }

        if ($bin -notin $entries) {
            $updated = $bin
            if ($current) {
                $updated += ";$current"
            }

            [Environment]::SetEnvironmentVariable('Path', $updated, $scope)
        }
    }

    Write-Host "Installed $reported at $target"
    Write-Host "Examples, manual and licenses: $data"
    Write-Host 'For non-commercial use. Includes Mixbox 2.0 by Secret Weapons (CC BY-NC 4.0).'
    Write-Host 'Get started with nighthawk init study or nighthawk guide.'
}
