# Get-FontCopyright: the copyright strings (name ID 0) in a TrueType font's name table, from the
# Windows Unicode records (platform 3, encoding 1, UTF-16BE). Dot-sourced by
# third-party-notices.ps1, which needs Ubuntu-Light.ttf's own notice: the font's licence file,
# UFL.txt, does not carry it (quality-gate-and-release, criterion 19).

function Get-FontCopyright([string] $Path) {
    $b = [System.IO.File]::ReadAllBytes($Path)
    $u16 = { param($o) ([int]$b[$o] -shl 8) -bor $b[$o + 1] }
    $u32 = { param($o) ([long](& $u16 $o) -shl 16) -bor (& $u16 ($o + 2)) }
    $name = $null
    for ($i = 0; $i -lt (& $u16 4); $i++) {
        $rec = 12 + 16 * $i
        if ([System.Text.Encoding]::ASCII.GetString($b, $rec, 4) -eq 'name') { $name = & $u32 ($rec + 8) }
    }
    if ($null -eq $name) { throw "no name table in $Path" }
    $strings = $name + (& $u16 ($name + 4))
    for ($i = 0; $i -lt (& $u16 ($name + 2)); $i++) {
        $r = $name + 6 + 12 * $i
        if ((& $u16 $r) -eq 3 -and (& $u16 ($r + 2)) -eq 1 -and (& $u16 ($r + 6)) -eq 0) {
            [System.Text.Encoding]::BigEndianUnicode.GetString($b, $strings + (& $u16 ($r + 10)), (& $u16 ($r + 8)))
        }
    }
}
