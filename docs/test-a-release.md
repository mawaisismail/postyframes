# Test a release on your graphics chip

You have a Windows or Linux computer with an NVIDIA, AMD or Intel graphics chip. We do not: our tests run on machines without one. In about 15 minutes you render three films with PostyFrames, a program that makes videos from a file, and tell us what happened. You need no knowledge of the project and no account for anything but the report (GitHub).

Everything stays in one folder, `pf-test` in your home folder, apart from small notes the program keeps in `.postyframes` there. Delete both when you are done. Nothing is installed except the tools in step 1.

Run the blocks one after the other, in the same window.

## Linux (x86_64; the install line is for Ubuntu and Debian)

1. Tools. Keep the graphics driver you have.

```sh
sudo apt-get update
sudo apt-get install -y curl ffmpeg libfontconfig1 libvulkan1 mesa-vulkan-drivers vulkan-tools pciutils
```

2. Get the newest release and check its checksum. The second to last command must end with `OK`. If it does not, stop and tell us.

```sh
mkdir -p ~/pf-test/program && cd ~/pf-test
V=$(curl -fsSL -o /dev/null -w '%{url_effective}' https://github.com/xhusnain/postyframes/releases/latest); V=${V##*/}
curl -fLO "https://github.com/xhusnain/postyframes/releases/download/$V/postyframes-$V-linux-x64.tar.gz"
curl -fLO "https://github.com/xhusnain/postyframes/releases/download/$V/postyframes-$V-linux-x64.tar.gz.sha256"
sha256sum -c "postyframes-$V-linux-x64.tar.gz.sha256"
tar -xzf "postyframes-$V-linux-x64.tar.gz" -C program
```

3. Your computer, and what the program finds. `chip` draws a short film twice and can take a few minutes.

```sh
PF="$HOME/pf-test/program/postyframes"
"$PF" version
lspci | grep -iE 'vga|3d|display'
vulkaninfo --summary 2>/dev/null | grep -E 'deviceName|deviceType|driverName|driverInfo'
grep -m1 'model name' /proc/cpuinfo
nproc
free -h | grep Mem
"$PF" chip
```

4. The three films: flat, 3D, and long (five minutes).

```sh
curl -fL -o source.tar.gz "https://github.com/xhusnain/postyframes/archive/refs/tags/$V.tar.gz"
mkdir -p source && tar -xzf source.tar.gz -C source --strip-components=1
cat > long.html <<'FILM'
<film width="1920" height="1080" fps="30">
  <style>
    film { background: #101a2c; color: #f4f1e8; font-family: Inter }
    h1 { font-size: 110px }
    .n { font-size: 200px; font-weight: 800; color: #ffb83d }
    .dot { position: absolute; left: 160px; top: 800px; width: 160px; height: 160px; border-radius: 80px; background: #ffb83d; animation: go 4s ease-in-out infinite alternate }
    @keyframes go { from { transform: translateX(0px) } to { transform: translateX(1440px) } }
  </style>
  <scene duration="300s">
    <h1>Five minutes, counted</h1>
    <div class="n" count-from="0" count-duration="300s" count-ease="linear">300</div>
    <div class="dot"></div>
  </scene>
</film>
FILM
"$PF" render source/templates/event-invite/film.html -o flat.mp4
"$PF" render source/templates/product-turntable/film.html -o three.mp4
"$PF" render long.html -o long.mp4
```

## Windows (x64), in PowerShell

1. Tools. Then **close the window and open PowerShell again**, so that `ffmpeg` is found.

```powershell
winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements
```

2. Get the newest release and check its checksum. The second to last command must print `True`. If it does not, stop and tell us.

```powershell
New-Item -ItemType Directory -Force "$HOME\pf-test" | Out-Null
Set-Location "$HOME\pf-test"
$V = (Invoke-RestMethod https://api.github.com/repos/xhusnain/postyframes/releases/latest).tag_name
$F = "postyframes-$V-windows-x64.zip"
curl.exe -fLO "https://github.com/xhusnain/postyframes/releases/download/$V/$F"
curl.exe -fLO "https://github.com/xhusnain/postyframes/releases/download/$V/$F.sha256"
(Get-FileHash $F -Algorithm SHA256).Hash -eq ((Get-Content "$F.sha256") -split '\s+')[0]
Expand-Archive -Force $F program
```

3. Your computer, and what the program finds. `chip` draws a short film twice and can take a few minutes.

```powershell
$PF = "$HOME\pf-test\program\postyframes.exe"
& $PF version
Get-CimInstance Win32_VideoController | Format-List Name, DriverVersion
(Get-CimInstance Win32_Processor).Name
[math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
& $PF chip
```

4. The three films: flat, 3D, and long (five minutes).

```powershell
curl.exe -fL -o source.tar.gz "https://github.com/xhusnain/postyframes/archive/refs/tags/$V.tar.gz"
New-Item -ItemType Directory -Force source | Out-Null
tar -xzf source.tar.gz -C source --strip-components=1
@'
<film width="1920" height="1080" fps="30">
  <style>
    film { background: #101a2c; color: #f4f1e8; font-family: Inter }
    h1 { font-size: 110px }
    .n { font-size: 200px; font-weight: 800; color: #ffb83d }
    .dot { position: absolute; left: 160px; top: 800px; width: 160px; height: 160px; border-radius: 80px; background: #ffb83d; animation: go 4s ease-in-out infinite alternate }
    @keyframes go { from { transform: translateX(0px) } to { transform: translateX(1440px) } }
  </style>
  <scene duration="300s">
    <h1>Five minutes, counted</h1>
    <div class="n" count-from="0" count-duration="300s" count-ease="linear">300</div>
    <div class="dot"></div>
  </scene>
</film>
'@ | Set-Content -Encoding ascii long.html
& $PF render source\templates\event-invite\film.html -o flat.mp4
& $PF render source\templates\product-turntable\film.html -o three.mp4
& $PF render long.html -o long.mp4
```

## What has been tried

On 27 December 2026, with v0.9.37: the Linux blocks ran word for word in a clean Ubuntu 24.04 container and the Windows blocks on a Windows machine, both on GitHub. All three films were written. Neither machine has a graphics chip: `chip` said so and the processor drew the 3D, in about two and a half minutes on 4 processor threads. **Nobody has run this page on a real NVIDIA, AMD or Intel chip.** That is what we ask you for.

## What to look at

Open `flat.mp4`, `three.mp4` and `long.mp4` in `pf-test` and watch them, with sound.

| Film | Right | Tell us if |
|---|---|---|
| `flat.mp4` | Sharp words, nothing cut off, music | Missing or broken letters, no sound |
| `three.mp4` | A speaker that turns, soft shadows and reflections | Black or empty pictures, flicker, blocks, speckles, odd colours |
| `long.mp4` | The number counts to 300, the dot moves evenly for five minutes | It stops, jumps or ends early |

## Report

[Open the form](https://github.com/xhusnain/postyframes/issues/new?template=release-test.yml) and paste:

- what `version` and `chip` printed, all of it,
- your chip and driver, processor and memory, from step 3,
- the line of each `render` that starts with the film's name (`flat.mp4 ...`). It holds the time, and for `three.mp4` it says `3D by the graphics chip` or `3D by the processor` and why. Do not leave that part out.

If a command failed, paste its message. A test where the chip was not used is as useful as one where it was.

**Never paste** your name, the computer's name, a path that holds your user name (`/home/you/...`, `C:\Users\you\...`: write `~` instead), serial numbers or device IDs, tokens or passwords, or the whole output of tools such as `vulkaninfo` or `dxdiag`. Look through your text once before you send it.
