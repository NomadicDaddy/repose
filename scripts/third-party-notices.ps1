# Writes THIRD-PARTY-NOTICES.md at the repository root: every Rust crate linked into the release
# executable for this host (normal dependencies reached from the repose binary without passing
# through a proc-macro crate; build-only, dev-only and proc-macro crates are compile-time inputs,
# not shipped code), with its licence expression, repository and the licence texts from its own
# package, each distinct text printed once; and every vendored file with its licence text. A crate
# whose package carries no licence file fails the run. qc.ps1 runs -Check and copies the file
# beside the executable. Usage: pwsh scripts/third-party-notices.ps1 [-Check]
param(
    # Exit 1 instead of writing when the file on disk differs, byte for byte, from what would be written.
    [switch] $Check
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$hostLine = rustc -vV | Select-String '^host: (.+)$'
if ($LASTEXITCODE -ne 0 -or -not $hostLine) { Write-Host 'FAILED: rustc -vV'; exit 1 }
$hostTriple = $hostLine.Matches[0].Groups[1].Value.Trim()
$metaJson = cargo metadata --format-version 1 --locked --filter-platform $hostTriple
if ($LASTEXITCODE -ne 0) { Write-Host 'FAILED: cargo metadata --locked'; exit 1 }
$meta = $metaJson | ConvertFrom-Json
$byId = @{}
foreach ($p in $meta.packages) { $byId[$p.id] = $p }
$rootId = ($meta.packages | Where-Object { $_.name -eq 'repose' }).id

function Is-ProcMacro($pkg) {
    foreach ($t in $pkg.targets) { if ($t.kind -contains 'proc-macro') { return $true } }
    return $false
}

# The shipped set is cargo tree's normal-edge closure from the binary, with proc-macro edges cut,
# so crates only a proc-macro reaches stay out. cargo metadata's resolve lists a feature-disabled
# optional dependency with a null kind too (egui_glow and glutin under eframe), so walking those
# edges listed crates the executable never links.
$treeLines = cargo tree -p repose --target $hostTriple -e normal,no-proc-macro --prefix none --format '{p}' --locked
if ($LASTEXITCODE -ne 0) { Write-Host 'FAILED: cargo tree --locked'; exit 1 }
$linked = @{}
foreach ($t in $treeLines) {
    if ($t -match '^(\S+) v(\S+)') { $linked["$($Matches[1]) $($Matches[2])"] = $true }
}
$seen = @{}
foreach ($p in $meta.packages) {
    if ($linked.ContainsKey("$($p.name) $($p.version)")) { $seen[$p.id] = $true }
}
if (-not $seen.ContainsKey($rootId)) { Write-Host 'FAILED: cargo tree did not list the repose binary'; exit 1 }
$workspace = @($meta.workspace_members)
$crates = $seen.Keys |
    Where-Object { $workspace -notcontains $_ -and -not (Is-ProcMacro $byId[$_]) } |
    ForEach-Object { $byId[$_] } |
    Sort-Object name, version

# Crates whose packages carry no licence file: the texts come from licenses/<folder>, fetched
# from their repositories (licenses/SOURCE.md says where and when).
$fetched = @{
    'ecolor' = 'egui'; 'eframe' = 'egui'; 'egui' = 'egui'
    'egui_system_font_provider' = 'egui'; 'egui-wgpu' = 'egui'; 'egui-winit' = 'egui'
    'emath' = 'egui'; 'epaint' = 'egui'; 'epaint_default_fonts' = 'egui'
    'accesskit' = 'accesskit'; 'accesskit_consumer' = 'accesskit'
    'accesskit_windows' = 'accesskit'; 'accesskit_winit' = 'accesskit'
    'clipboard-win' = 'clipboard-win'; 'profiling' = 'profiling'; 'spirv' = 'rspirv'
}
$licencePattern = '^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE|OFL|UFL)'
# Licence files whose names do not say so, named per crate and required to exist, so a renamed
# or dropped file fails the run instead of silently leaving a text out (Morticia L-4 on 1a4888a):
# the fonts compiled into epaint_default_fonts carry their licences as fonts/<name>.txt.
$explicit = @{
    'epaint_default_fonts' = @('fonts/egui-icons.txt', 'fonts/emoji-icon-font-mit-license.txt', 'fonts/Hack-Regular.txt')
}

# Licence texts, each distinct text once, remembering which crate files carry it. A package is
# searched two folders deep, since font licences sit beside the fonts.
$texts = [ordered]@{}
$missing = New-Object System.Collections.Generic.List[string]
$filesOf = @{}
foreach ($c in $crates) {
    $dir = Split-Path -Parent $c.manifest_path
    $files = @(Get-ChildItem -Path $dir -File -Recurse -Depth 2 |
        Where-Object { $_.Name -match $licencePattern } |
        Sort-Object FullName)
    if ($explicit.ContainsKey($c.name)) {
        foreach ($rel in $explicit[$c.name]) {
            $path = Join-Path $dir $rel
            if (-not (Test-Path $path)) { Write-Host "FAILED: $($c.name) $($c.version) has no $rel"; exit 1 }
            $files = @($files) + @(Get-Item $path)
        }
    }
    if ($fetched.ContainsKey($c.name)) {
        $extra = @(Get-ChildItem -Path (Join-Path $root "licenses/$($fetched[$c.name])") -File | Sort-Object Name)
        $files = @($files) + $extra
    }
    if ($files.Count -eq 0) { $missing.Add("$($c.name) $($c.version)"); continue }
    $names = New-Object System.Collections.Generic.List[string]
    foreach ($f in $files) {
        $bytes = [System.IO.File]::ReadAllBytes($f.FullName)
        $hash = [System.BitConverter]::ToString([System.Security.Cryptography.SHA256]::HashData($bytes)).Replace('-', '').Substring(0, 16)
        if (-not $texts.Contains($hash)) {
            $texts[$hash] = @{ text = [System.Text.Encoding]::UTF8.GetString($bytes); users = New-Object System.Collections.Generic.List[string] }
        }
        $shown = if ($f.FullName.StartsWith($dir)) { $f.FullName.Substring($dir.Length + 1).Replace('\', '/') } else { "licenses/$($fetched[$c.name])/$($f.Name)" }
        $texts[$hash].users.Add("$($c.name) $($c.version): $shown")
        $names.Add("$shown ($hash)")
    }
    $filesOf[$c.id] = $names -join ', '
}
if ($missing.Count -gt 0) {
    Write-Host "FAILED: no license file in the package or under licenses/ for: $($missing -join ', ')"
    exit 1
}

# Ubuntu Light's copyright line is only in the font's name table, not in UFL.txt, so it is read
# from the compiled font and printed above that licence text (quality-gate-and-release,
# criterion 19).
. (Join-Path $PSScriptRoot 'font-copyright.ps1')
$fontNotices = @{}
foreach ($c in @($crates | Where-Object { $_.name -eq 'epaint_default_fonts' })) {
    $ttf = Join-Path (Split-Path -Parent $c.manifest_path) 'fonts/Ubuntu-Light.ttf'
    if (-not (Test-Path -LiteralPath $ttf)) { Write-Host "FAILED: $($c.name) $($c.version) has no fonts/Ubuntu-Light.ttf"; exit 1 }
    $notice = @(Get-FontCopyright $ttf | Where-Object { $_ -match '^Copyright 2011 Canonical Ltd\..*Ubuntu Font Licence 1\.0$' })
    if ($notice.Count -ne 1) { Write-Host 'FAILED: Ubuntu-Light.ttf has no Canonical copyright notice in its name table'; exit 1 }
    $user = "$($c.name) $($c.version): fonts/UFL.txt"
    if (-not @($texts.Values | Where-Object { $_.users -contains $user })) { Write-Host "FAILED: $user is not reproduced"; exit 1 }
    $fontNotices[$user] = $notice[0]
}

# two-face compiles syntax and theme dumps into the executable. Their collected notices are
# separate from the crate's own MIT/Apache licence files and must travel with the release pair.
$twoFace = @($crates | Where-Object { $_.name -eq 'two-face' })
if ($twoFace.Count -ne 1 -or $twoFace[0].version -ne '0.5.3+bat-0.27.0') {
    Write-Host 'FAILED: update the embedded two-face notices for the locked two-face version'
    exit 1
}
$twoFacePath = Join-Path $root 'licenses/two-face/acknowledgements_full.md'
if (-not (Test-Path -LiteralPath $twoFacePath)) {
    Write-Host 'FAILED: missing two-face syntax and theme acknowledgements'
    exit 1
}
$twoFaceBytes = [System.IO.File]::ReadAllBytes($twoFacePath)
$twoFaceHash = [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($twoFaceBytes))
if ($twoFaceHash -ne 'F3D13B88331E15FF11B2DB15873C29D0934FFAAA336AA4AC4BA8C97F6DA5C224') {
    Write-Host 'FAILED: two-face syntax and theme acknowledgements differ from the pinned upstream text'
    exit 1
}
$twoFaceText = [System.Text.UTF8Encoding]::new($false, $true).GetString($twoFaceBytes)

# repose's own licence, reproduced in the preamble and shipped as LICENSE beside the executable.
$ownLicence = Join-Path $root 'LICENSE'
if (-not (Test-Path -LiteralPath $ownLicence)) { Write-Host 'FAILED: missing LICENSE'; exit 1 }

# A crate offered under alternatives names the branch repose distributes it under; the generator
# fails if the crate or that branch leaves the expression, so the election is never stale.
$elections = @{ 'self_cell' = 'Apache-2.0' }
foreach ($name in $elections.Keys) {
    $c = @($crates | Where-Object { $_.name -eq $name })
    if ($c.Count -ne 1 -or $c[0].license -notmatch [regex]::Escape($elections[$name])) {
        Write-Host "FAILED: the $name election ($($elections[$name])) no longer matches its license expression"
        exit 1
    }
}

# The Rust standard library, statically linked into every Rust executable: the toolchain ships its
# own notice for it, staged beside the executable as RUST-STD-COPYRIGHT.html; its version and hash
# are written here, so a toolchain change makes -Check fail until this file is regenerated.
$rustVersion = (rustc -V).Trim()
$sysroot = (rustc --print sysroot).Trim()
$stdNotice = Join-Path $sysroot 'share\doc\rust\COPYRIGHT-library.html'
if (-not (Test-Path -LiteralPath $stdNotice)) { Write-Host "FAILED: missing $stdNotice"; exit 1 }
$stdHash = [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData([System.IO.File]::ReadAllBytes($stdNotice)))
# Runtime crates of the standard library for this target with panic=unwind; compile-time and test
# crates in the sysroot (test, getopts, proc_macro, profiler_builtins, panic_abort and the like)
# are not linked into repose.exe. Each must exist in the sysroot or the run fails.
$stdCrates = @('alloc', 'cfg_if', 'compiler_builtins', 'core', 'hashbrown', 'panic_unwind',
    'rustc_demangle', 'rustc_std_workspace_alloc', 'rustc_std_workspace_core', 'std', 'std_detect',
    'unwind', 'windows_link')
$stdLib = Join-Path $sysroot "lib\rustlib\$hostTriple\lib"
foreach ($s in $stdCrates) {
    if (-not (Get-ChildItem -Path $stdLib -Filter "lib$s-*.rlib" -ErrorAction SilentlyContinue)) {
        Write-Host "FAILED: lib$s is not in $stdLib"; exit 1
    }
}

$lines = New-Object System.Collections.Generic.List[string]
$lines.Add('# Third-party notices')
$lines.Add('')
$lines.Add('repose is under the MIT license (also shipped as LICENSE):')
$lines.Add('')
$lines.Add('```')
foreach ($l in (Get-Content $ownLicence)) { $lines.Add($l) }
$lines.Add('```')
$lines.Add('')
$lines.Add('It ships one executable that links the Rust crates below and compiles in the')
$lines.Add('vendored files after them. Each crate is under the license its authors chose, given as its')
$lines.Add('SPDX expression from the crate metadata, and every license, copying and notice file found in')
$lines.Add('its package (or, for a crate that publishes none in its package, fetched from its repository')
$lines.Add('into licenses/, see licenses/SOURCE.md) is reproduced in the License texts section, each')
$lines.Add('distinct text once. The list is')
$lines.Add('the closure of normal dependencies from the repose binary, not entered through proc-macro')
$lines.Add("crates; build-only, dev-only and proc-macro crates are compile-time inputs and are not listed.")
$lines.Add("Generated by scripts/third-party-notices.ps1 from ``cargo tree -e normal,no-proc-macro`` and")
$lines.Add("``cargo metadata --locked`` for $hostTriple;")
$lines.Add('run it after a dependency change (the gate fails when this file is stale).')
$lines.Add('')
$lines.Add("## Rust crates ($($crates.Count))")
$lines.Add('')
$lines.Add('| Crate | Version | License | Source | License files (text id) |')
$lines.Add('|---|---|---|---|---|')
foreach ($c in $crates) {
    $licence = if ($c.license) { $c.license } else { 'not declared' }
    $source = if ($c.repository) { $c.repository } else { '' }
    $lines.Add("| $($c.name) | $($c.version) | $licence | $source | $($filesOf[$c.id]) |")
}
$lines.Add('')
$lines.Add('### Licenses in use')
$lines.Add('')
$crates | Group-Object { if ($_.license) { $_.license } else { 'not declared' } } | Sort-Object Name | ForEach-Object {
    $lines.Add("- $($_.Name): $($_.Count)")
}
$lines.Add('')
$lines.Add('### Elections')
$lines.Add('')
foreach ($name in ($elections.Keys | Sort-Object)) {
    $c = @($crates | Where-Object { $_.name -eq $name })[0]
    $lines.Add("- $name $($c.version) is offered as ``$($c.license)``; repose distributes it under $($elections[$name]). The other texts in its package are reproduced below as upstream alternatives.")
}
$lines.Add('')
$lines.Add('## Rust standard library')
$lines.Add('')
$lines.Add("Built with $rustVersion. The standard library runtime for $hostTriple with")
$lines.Add("panic=unwind is statically linked into the executable: $($stdCrates -join ', ').")
$lines.Add('Its terms (Apache-2.0 OR MIT, with Unicode-3.0 for the Unicode tables in core, and each')
$lines.Add('out-of-tree crate''s own notices) are in the toolchain''s notice file, shipped beside the')
$lines.Add('executable as `RUST-STD-COPYRIGHT.html`, copied byte for byte from')
$lines.Add("``share/doc/rust/COPYRIGHT-library.html`` in the sysroot (SHA-256 $stdHash).")
$lines.Add('That file covers every crate the standard library is built from, so it lists more than')
$lines.Add('repose links.')
$lines.Add('')
$lines.Add('## Vendored files')
$lines.Add('')
$lines.Add('### PowerShell grammar (crates/app/syntaxes/PowerShell)')
$lines.Add('')
$lines.Add('`PowerShell.sublime-syntax` from <https://github.com/SublimeText/PowerShell>, MIT, compiled')
$lines.Add('into the executable; provenance and the one local edit are in `SOURCE.md` beside it. Its')
$lines.Add('license:')
$lines.Add('')
$lines.Add('```')
foreach ($l in (Get-Content (Join-Path $root 'crates/app/syntaxes/PowerShell/LICENSE.txt'))) { $lines.Add($l) }
$lines.Add('```')
$lines.Add('')
$lines.Add('### two-face 0.5.3+bat-0.27.0 embedded syntax and theme dumps')
$lines.Add('')
$lines.Add('`two_face::syntax::extra_newlines` and `two_face::theme::extra` compile in the')
$lines.Add('`syntaxes-fancy-newlines.bin` and `themes.bin` dumps. The full upstream syntax and')
$lines.Add('theme acknowledgements below are pinned in `licenses/two-face/`; see `licenses/SOURCE.md`.')
$lines.Add('')
foreach ($l in ($twoFaceText -split "`r?`n")) { $lines.Add($l.TrimEnd()) }
$lines.Add('')
$lines.Add('## Not shipped')
$lines.Add('')
$lines.Add('Git is a prerequisite the user installs; repose runs the git on PATH and bundles none. The')
$lines.Add('editor and terminal it opens (VS Code, Windows Terminal, pwsh) are likewise the user''s own.')
$lines.Add('Segoe UI and Cascadia are read from the Windows font folder at run time, never copied; the')
$lines.Add('fallback fonts are those the egui crates above bundle, under the licenses listed for them.')
$lines.Add('')
$lines.Add("## License texts ($($texts.Count) distinct)")
$lines.Add('')
$lines.Add('Each text once, headed by the crate files that carry it (text id in the table above).')
foreach ($hash in $texts.Keys) {
    $lines.Add('')
    $lines.Add("### $hash")
    $lines.Add('')
    foreach ($u in $texts[$hash].users) { $lines.Add("- $u") }
    foreach ($u in $texts[$hash].users) {
        if ($fontNotices.ContainsKey($u)) { $lines.Add(''); $lines.Add("Ubuntu Light copyright notice, from the font's name table: $($fontNotices[$u])") }
    }
    $lines.Add('')
    $lines.Add('```')
    foreach ($l in ($texts[$hash].text -split "`r?`n")) { $lines.Add($l) }
    # A text that ended in a newline split into a trailing empty line; drop it.
    while ($lines[$lines.Count - 1] -eq '') { $lines.RemoveAt($lines.Count - 1) }
    $lines.Add('```')
}

# Reproduced texts keep their trailing spaces: the licence is copied as its authors wrote it.
$text = ($lines -join "`n") + "`n"
$bytes = (New-Object System.Text.UTF8Encoding $false).GetBytes($text)
$out = Join-Path $root 'THIRD-PARTY-NOTICES.md'
if ($Check) {
    # Bytes, not decoded text, so a BOM or an encoding difference counts too (Roger 5Q-2 on 1a4888a).
    $current = if (Test-Path $out) { [System.IO.File]::ReadAllBytes($out) } else { [byte[]]@() }
    if ($current.Length -ne $bytes.Length -or -not [System.Linq.Enumerable]::SequenceEqual([byte[]]$current, [byte[]]$bytes)) {
        Write-Host 'FAILED: THIRD-PARTY-NOTICES.md is out of date; run scripts/third-party-notices.ps1'
        exit 1
    }
    Write-Host "THIRD-PARTY-NOTICES.md is current ($($crates.Count) crates, $($texts.Count) license texts)"
    exit 0
}
[System.IO.File]::WriteAllBytes($out, $bytes)
Write-Host "wrote $out ($($crates.Count) crates, $($texts.Count) license texts)"
