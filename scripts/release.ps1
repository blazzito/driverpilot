# Publica una versión de DriverPilot en GitHub Releases (blazzito/driverpilot).
#
#   .\scripts\release.ps1
#
# Antes: subir la versión en Cargo.toml y package.json (las dos iguales),
# escribir su sección "## <versión>" en CHANGELOG.md (español) y
# CHANGELOG.en.md (inglés), hacer commit y push a main. Las notas del release
# son las dos secciones; -Notes las reemplaza.
#
# Compila el instalador y crea el release v<versión> en el commit actual.
param(
    [string]$Notes = ""
)
$ErrorActionPreference = "Stop"
$repo = "blazzito/driverpilot"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    # --- Versión: igual en los dos archivos ------------------------------------
    $version = (Select-String -Path "Cargo.toml" -Pattern '^version = "(.+)"' |
        Select-Object -First 1).Matches[0].Groups[1].Value
    $npmVersion = (Get-Content "package.json" -Raw | ConvertFrom-Json).version
    if ($npmVersion -ne $version) {
        throw "Las versiones no coinciden: Cargo.toml $version, package.json $npmVersion"
    }
    $tag = "v$version"

    # --- Notas: la sección "## <versión>" de CHANGELOG.md y CHANGELOG.en.md ----
    function Get-Section([string]$file) {
        $path = Join-Path $root $file
        if (-not (Test-Path $path)) { return "" }
        $lines = [System.IO.File]::ReadAllLines($path, [System.Text.Encoding]::UTF8)
        $section = New-Object System.Collections.Generic.List[string]
        $inside = $false
        foreach ($line in $lines) {
            if ($line -match '^##\s+(.+?)\s*$') {
                if ($inside) { break }
                $inside = ($Matches[1] -eq $version)
                continue
            }
            if ($inside) { $section.Add($line) }
        }
        return ($section -join "`n").Trim()
    }
    if (-not $Notes) {
        $es = Get-Section "CHANGELOG.md"
        $en = Get-Section "CHANGELOG.en.md"
        if (-not $es) { throw "CHANGELOG.md no tiene notas para la versión $version (## $version)." }
        if (-not $en) { throw "CHANGELOG.en.md no tiene notas para la versión $version (## $version)." }
        # Las dos: español y, debajo, inglés.
        $Notes = "$es`n`n---`n`n$en"
    }

    # --- El release sale del commit que ya está en GitHub -----------------------
    if (git status --porcelain) { throw "Hay cambios sin commit." }
    git fetch --quiet origin
    if ($LASTEXITCODE -ne 0) { throw "No se pudo consultar GitHub (git fetch)." }
    $head = (git rev-parse HEAD).Trim()
    $remote = (git rev-parse origin/main).Trim()
    if ($head -ne $remote) { throw "HEAD ($head) no es origin/main ($remote): haz push o actualiza primero." }

    # --- Token de blazzito solo mientras corre el script --------------------------
    $token = (gh auth token -u blazzito)
    if ($LASTEXITCODE -ne 0 -or -not $token) { throw "No hay sesión de gh para blazzito (gh auth login)." }
    $env:GH_TOKEN = $token.Trim()

    # gh escribe en stderr si el release no existe: con "Stop", PowerShell 5.1
    # lo convertiría en excepción, así que aquí se relaja.
    $ErrorActionPreference = "Continue"
    gh release view $tag --repo $repo 2>&1 | Out-Null
    $exists = ($LASTEXITCODE -eq 0)
    $ErrorActionPreference = "Stop"
    if ($exists) { throw "El release $tag ya existe." }

    # --- Compilar ---------------------------------------------------------------
    npm run tauri build
    if ($LASTEXITCODE -ne 0) { throw "Falló la compilación." }

    $bundle = Join-Path $root "target\release\bundle\nsis"
    $setupName = "DriverPilot_${version}_x64-setup.exe"
    $setup = Join-Path $bundle $setupName
    if (-not (Test-Path $setup)) { throw "No se generó el instalador $setup" }

    # Las notas van en un archivo: PowerShell 5.1 parte los argumentos con
    # comillas dobles al pasarlos a un programa externo.
    $notesPath = Join-Path $bundle "release-notes.md"
    [System.IO.File]::WriteAllText($notesPath, $Notes, (New-Object System.Text.UTF8Encoding $false))
    gh release create $tag $setup --repo $repo --target $head --title "DriverPilot $version" --notes-file $notesPath
    if ($LASTEXITCODE -ne 0) { throw "No se pudo crear el release." }
    Write-Host "Publicado: https://github.com/$repo/releases/tag/$tag"
}
finally {
    Remove-Item env:GH_TOKEN -ErrorAction SilentlyContinue
    Pop-Location
}
