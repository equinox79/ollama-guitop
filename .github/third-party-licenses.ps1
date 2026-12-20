# このマシン向けのバイナリに入る依存ライブラリの著作権表示とライセンス本文を、1 つのファイルに集める
param([string]$Out = 'THIRD-PARTY-LICENSES.txt')
$ErrorActionPreference = 'Stop'

$target = (rustc -vV | Select-String '^host: (.+)$').Matches[0].Groups[1].Value
# 実行ファイルに入る依存だけ（ビルド用と開発用は除く）
$used = cargo tree --locked --target $target -e normal --prefix none --format '{p}' |
    ForEach-Object { if ($_ -match '^(\S+) v(\S+)') { "$($Matches[1]) $($Matches[2])" } } |
    Sort-Object -Unique
if ($LASTEXITCODE -ne 0 -or -not $used) { throw 'cargo tree failed' }
$meta = cargo metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json -AsHashtable   # 大文字と小文字だけが違う feature 名があるため
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$packages = @{}
foreach ($p in $meta.packages) { $packages["$($p.name) $($p.version)"] = $p }

$pattern = '^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)'
function Read-License($file) {
    $text = (Get-Content -LiteralPath $file.FullName -Raw)
    # git のシンボリックリンクは、環境によっては行き先を書いただけのファイルになる
    if ($text.Trim() -match '^\.\.?[/\\][^\r\n]+$') {
        $text = Get-Content -LiteralPath (Join-Path $file.DirectoryName $text.Trim()) -Raw
    }
    $text.Replace("`r`n", "`n").Trim()
}
function Find-LicenseFiles($package) {
    $dir = Split-Path $package.manifest_path
    # ワークスペースの中のクレートは、本文がリポジトリの根にだけあることがある
    $depth = if ($package.source -like 'git+*') { 4 } else { 1 }
    for ($i = 0; $i -lt $depth -and $dir; $i++) {
        $files = @(Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match $pattern | Sort-Object Name)
        if ($files) { return $files }
        $dir = Split-Path $dir
    }
}

$entries = [System.Collections.Generic.List[string]]::new()
$texts = [ordered]@{}   # 同じ本文は 1 回だけ載せる
$missing = @()
foreach ($key in $used) {
    $p = $packages[$key]
    if (-not $p) { throw "not found in metadata: $key" }
    if ($p.name -eq 'ollama-watchtower') { continue }
    $ids = foreach ($f in (Find-LicenseFiles $p)) {
        $body = Read-License $f
        if (-not $texts.Contains($body)) { $texts[$body] = $texts.Count + 1 }
        "$($f.Name) [$($texts[$body])]"
    }
    if (-not $ids) { $missing += $p }
    $lines = @("$key", "  License: $($p.license)")
    if ($p.authors) { $lines += "  Authors: $($p.authors -join ', ')" }
    if ($p.repository) { $lines += "  Source: $($p.repository)" }
    $lines += if ($ids) { "  Texts: $($ids -join ', ')" } else { '  Texts: パッケージに本文がないので、下の標準の本文を参照' }
    $entries.Add($lines -join "`n")
}

$report = [System.Text.StringBuilder]::new()
[void]$report.Append("ollama-watchtower ($target) に含まれる依存ライブラリのライセンス`n`n")
[void]$report.Append(($entries -join "`n`n") + "`n")
foreach ($body in $texts.Keys) {
    [void]$report.Append("`n$('=' * 72)`n[$($texts[$body])]`n$('=' * 72)`n$body`n")
}

if ($missing) {
    # 本文を持たないクレート向けに、SPDX の識別子ごとの標準の本文を、持っているクレートから借りる
    $standard = @{ 'Apache-2.0' = 'Apache License\s+Version 2\.0'; 'MIT' = 'Permission is hereby granted, free of charge' }
    $needed = $missing | ForEach-Object { $_.license -split '\s+(?:OR|AND)\s+|/' } | ForEach-Object { $_.Trim('() ') } | Sort-Object -Unique
    foreach ($id in $needed) {
        if (-not $standard.ContainsKey($id)) { continue }
        $body = $texts.Keys | Where-Object { $_ -match $standard[$id] } | Sort-Object Length | Select-Object -First 1
        if (-not $body) { throw "no standard text for $id" }
        [void]$report.Append("`n標準の本文 $id は [$($texts[$body])]`n")
    }
    # MIT も Apache-2.0 も選べないクレートがあれば、気づけるように失敗させる
    $uncovered = $missing | Where-Object { $_.license -notmatch 'MIT|Apache-2\.0' }
    if ($uncovered) { throw "license text missing: $(($uncovered | ForEach-Object { "$($_.name) ($($_.license))" }) -join ', ')" }
}

[System.IO.File]::WriteAllText([System.IO.Path]::GetFullPath($Out, (Get-Location).Path), $report.ToString())
"$Out : $($entries.Count) crates, $($texts.Count) texts, without own text: $(($missing.name) -join ', ')"
