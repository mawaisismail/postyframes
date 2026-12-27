& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'xhusnain/postyframes'
    $site = "https://github.com/$repo"
    $processor = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    if ($env:OS -ne 'Windows_NT') {
        throw "PostyFrames was not installed: this script is for Windows. On macOS and Linux use install.sh, see $site"
    }
    if ($processor -ne 'AMD64') {
        throw "PostyFrames was not installed: there is no ready program for Windows on $processor, only for x64. To build it yourself, see $site#build"
    }

    $version = (Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$repo/releases/latest").tag_name
    if ($version -notmatch '^v\d+\.\d+\.\d+$') {
        throw "PostyFrames was not installed: the latest release could not be found at $site/releases"
    }
    $folder = if ($env:PF_HOME) { $env:PF_HOME } else { Join-Path $env:USERPROFILE '.postyframes\bin' }
    $file = "postyframes-$version-windows-x64.zip"
    $link = "$site/releases/download/$version/$file"
    $work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
    New-Item -ItemType Directory $work | Out-Null

    try {
        Write-Host "PostyFrames $version for windows-x64"
        $zip = Join-Path $work $file
        Invoke-WebRequest -UseBasicParsing $link -OutFile $zip

        $sum = Join-Path $work 'sum'
        $listed = $true
        try {
            Invoke-WebRequest -UseBasicParsing "$link.sha256" -OutFile $sum
        } catch {
            if (-not $_.Exception.Response -or [int]$_.Exception.Response.StatusCode -ne 404) { throw }
            $listed = $false
        }
        if ($listed) {
            $wanted = ((Get-Content $sum -TotalCount 1) -split '\s+')[0]
            $found = (Get-FileHash -Algorithm SHA256 $zip).Hash
            if ($wanted -ne $found) {
                throw "PostyFrames was not installed: the checksum of $file is $found, but the release says $wanted. Nothing was changed"
            }
            Write-Host 'The checksum is right.'
        } elseif ([version]$version.Substring(1) -le [version]'0.9.22') {
            Write-Warning "Release $version was made before checksums were published. The download could not be checked."
        } else {
            throw "PostyFrames was not installed: release $version has no checksum for $file. Every release after v0.9.22 should have one. Nothing was changed"
        }

        $new = Join-Path $work 'new'
        Expand-Archive $zip $new
        foreach ($part in 'postyframes.exe', 'postyframes.wasm') {
            if (-not (Test-Path (Join-Path $new $part))) { throw "PostyFrames was not installed: $file holds no $part" }
        }
        $shown = & (Join-Path $new 'postyframes.exe') version
        if ($LASTEXITCODE -ne 0) { throw 'PostyFrames was not installed: the program does not start on this machine' }

        New-Item -ItemType Directory -Force $folder | Out-Null
        $folder = (Resolve-Path $folder).Path
        Copy-Item -Force (Join-Path $new 'postyframes.exe'), (Join-Path $new 'postyframes.wasm') $folder
        $licences = Join-Path $new 'THIRD-PARTY.txt'
        if (Test-Path $licences) { Copy-Item -Force $licences (Join-Path $folder 'postyframes-licenses.txt') }
        Write-Host "Installed: $folder\postyframes.exe ($shown)"

        if (($env:Path -split ';') -notcontains $folder) {
            Write-Host ''
            Write-Host 'This folder is not on your PATH. Your settings were not changed. For this window:'
            Write-Host "  `$env:Path = `"$folder;`$env:Path`""
            Write-Host 'Add the folder to Path in the Windows environment variables to keep it.'
        }
        if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
            Write-Host ''
            Write-Host 'ffmpeg is missing. Rendering a film with sound needs it.'
            Write-Host "Without it, `"$folder\postyframes.exe`" codec get is enough for silent .mp4 films."
        }
        Write-Host ''
        Write-Host "Next: & `"$folder\postyframes.exe`" guide"
    } finally {
        Remove-Item -Recurse -Force $work
    }
}
