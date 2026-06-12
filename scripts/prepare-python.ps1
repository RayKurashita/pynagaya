# Builds the bundled Python runtime into src-tauri/resources/python.
# Re-run after editing requirements-bundle.txt, then rebuild the app.
$ErrorActionPreference = "Stop"

$PythonUrl = "https://github.com/astral-sh/python-build-standalone/releases/download/20260610/cpython-3.12.13%2B20260610-x86_64-pc-windows-msvc-install_only.tar.gz"

# Norton Web Shield intercepts TLS; trust its root CA for pip if the bundle exists
$NortonCa = Join-Path $env:USERPROFILE ".claude\proxy-ca-bundle.pem"
if (Test-Path $NortonCa) { $env:PIP_CERT = $NortonCa }
$Dest = Join-Path $PSScriptRoot "..\src-tauri\resources\python"

if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }

$tar = Join-Path $env:TEMP "pbs-python.tar.gz"
$extract = Join-Path $env:TEMP "pbs-extract"
if (Test-Path $extract) { Remove-Item -Recurse -Force $extract }

Write-Host "Downloading $PythonUrl"
Invoke-WebRequest $PythonUrl -OutFile $tar
New-Item -ItemType Directory -Force $extract | Out-Null
& "$env:WINDIR\System32\tar.exe" -xzf $tar -C $extract
New-Item -ItemType Directory -Force (Split-Path $Dest) | Out-Null
Move-Item (Join-Path $extract "python") $Dest

$py = Join-Path $Dest "python.exe"
& $py -m pip install --no-warn-script-location -r (Join-Path $PSScriptRoot "requirements-bundle.txt")
if ($LASTEXITCODE -ne 0) { throw "pip install failed" }
& $py -m pip freeze | Out-File -Encoding utf8 (Join-Path $PSScriptRoot "requirements-bundle.lock.txt")

& $py -c "import nicegui, pandas, openpyxl, xlsxwriter, requests, pypdf, reportlab, docx, PIL, dateutil, jpholiday, chardet; print('bundle OK')"
if ($LASTEXITCODE -ne 0) { throw "import smoke test failed" }
