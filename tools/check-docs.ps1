# Docs check (reads only, changes nothing):
# - every numbered doc (docs/NN-*.md) must be reachable from the root README
#   (quality-08);
# - the root README and AGENTS link the feature index, which links both the
#   README and AGENTS for each feature directory;
# - a doc header that states "기준: 프로토콜 vN" must match PROTOCOL_VERSION in
#   crates/pod-protocol/src/protocol.rs (quality-09);
# - relative links in root Markdown and docs/**/*.md point at existing paths;
# - Markdown section links resolve to a heading or explicit HTML anchor.
#   External URLs, comments and fenced examples are skipped.
#   powershell -ExecutionPolicy Bypass -File tools/check-docs.ps1
#   powershell -ExecutionPolicy Bypass -File tools/check-docs.ps1 -SelfTest
param([string]$Root = (Join-Path $PSScriptRoot ".."), [switch]$SelfTest)
$ErrorActionPreference = "Stop"

function Remove-HiddenMarkdown([string]$text) {
  return [regex]::Replace($text, '(?ms)<!--.*?(?:-->|\z)|^ {0,3}(```|~~~)[^\r\n]*\r?\n.*?(?:^ {0,3}\1[ \t]*\r?$|\z)', '')
}

# Markdown inline links and images, outside code blocks/spans.
function Get-MarkdownLinks([string]$text) {
  $text = Remove-HiddenMarkdown $text
  $text = [regex]::Replace($text, '`[^`\r\n]+`', '')
  return [regex]::Matches($text, '(!?)\[[^\]]*\]\(\s*(<[^>]+>|[^)\s]+)(?:\s+"[^"]*")?\s*\)')
}

function Get-SectionIds([string]$text) {
  $text = Remove-HiddenMarkdown $text
  $ids = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
  foreach ($heading in [regex]::Matches($text, '(?m)^ {0,3}#{1,6}[ \t]+([^\r\n]+)')) {
    $title = $heading.Groups[1].Value -replace '[ \t]+#+[ \t]*$', ''
    $title = $title -replace '!?\[([^\]]*)\]\([^)]*\)', '$1' -replace '<[^>]+>', ''
    $slug = $title.Trim().ToLowerInvariant() -replace '[^\p{L}\p{M}\p{N}_ \t-]', '' -replace '[ \t]', '-'
    $candidate = $slug
    $suffix = 1
    while (-not $ids.Add($candidate)) {
      $candidate = "$slug-$suffix"
      $suffix++
    }
  }
  foreach ($anchor in [regex]::Matches($text, '(?i)<a\s+[^>]*\b(?:name|id)=["'']([^"'']+)["'']')) {
    [void]$ids.Add($anchor.Groups[1].Value)
  }
  return ,$ids
}

function Test-Docs([string]$root) {
  $docs = Join-Path $root "docs"
  $fail = @()
  $proto = [regex]::Match((Get-Content -LiteralPath (Join-Path $root "crates\pod-protocol\src\protocol.rs") -Raw), 'PROTOCOL_VERSION: u32 = (\d+)').Groups[1].Value
  if (-not $proto) { $fail += "PROTOCOL_VERSION not found in crates/pod-protocol/src/protocol.rs" }
  Get-ChildItem -LiteralPath $docs -File -Filter "*.md" | ForEach-Object {
    foreach ($m in [regex]::Matches((Get-Content -LiteralPath $_.FullName -Raw -Encoding UTF8), '기준: 프로토콜 v(\d+)')) {
      if ($m.Groups[1].Value -ne $proto) { $fail += "docs/$($_.Name) says protocol v$($m.Groups[1].Value), code is v$proto" }
    }
  }
  $rootDir = (Get-Item -LiteralPath $root).FullName.TrimEnd([IO.Path]::DirectorySeparatorChar)
  $links = 0
  $sections = 0
  $sectionIds = @{}
  $navigation = @{}
  $markdown = @(Get-ChildItem -LiteralPath $root -File -Filter "*.md") +
              @(Get-ChildItem -LiteralPath $docs -Recurse -File -Filter "*.md")
  foreach ($f in ($markdown | Sort-Object FullName)) {
    $rel = $f.FullName.Substring($rootDir.Length + 1) -replace '\\', '/'
    $navigation[$f.FullName] = @{}
    foreach ($link in Get-MarkdownLinks (Get-Content -LiteralPath $f.FullName -Raw -Encoding UTF8)) {
      $target = $link.Groups[2].Value
      $t = $target.Trim('<', '>')
      if ($t.StartsWith('//') -or $t -match '^[A-Za-z][A-Za-z0-9+.-]*:') { continue }
      $parts = $t -split '#', 2
      $p = [uri]::UnescapeDataString(($parts[0] -split '\?', 2)[0])
      $full = $f.FullName
      if ($p) {
        $links++
        $full = if ($p.StartsWith('/')) { Join-Path $rootDir $p.TrimStart('/') } else { Join-Path $f.DirectoryName $p }
        if (-not (Test-Path -LiteralPath $full)) {
          $fail += "$rel links $target, which does not exist"
          continue
        }
      }
      if ([IO.Path]::GetExtension($full) -ieq '.md' -and (Test-Path -LiteralPath $full -PathType Leaf)) {
        $full = (Get-Item -LiteralPath $full).FullName
        if ($parts.Count -eq 2 -and $parts[1]) {
          $sections++
          if (-not $sectionIds.ContainsKey($full)) {
            $sectionIds[$full] = Get-SectionIds (Get-Content -LiteralPath $full -Raw -Encoding UTF8)
          }
          if (-not $sectionIds[$full].Contains([uri]::UnescapeDataString($parts[1]))) {
            $fail += "$rel links $target, which has no matching section"
            continue
          }
        }
        if ($p -and -not $link.Groups[1].Value) {
          $navigation[$f.FullName][$full] = $true
        }
      }
    }
  }

  $featureRoot = Join-Path $docs 'features'
  $featureIndex = Join-Path $featureRoot 'README.md'
  if ($navigation.ContainsKey($featureIndex)) {
    foreach ($name in @('README.md', 'AGENTS.md')) {
      $entry = Join-Path $rootDir $name
      if (-not $navigation.ContainsKey($entry) -or -not $navigation[$entry].ContainsKey($featureIndex)) {
        $fail += "$name does not link docs/features/README.md"
      }
    }
    foreach ($dir in Get-ChildItem -LiteralPath $featureRoot -Directory) {
      foreach ($name in @('README.md', 'AGENTS.md')) {
        $page = Join-Path $dir.FullName $name
        $rel = "docs/features/$($dir.Name)/$name"
        if (-not $navigation.ContainsKey($page)) {
          $fail += "Feature documentation missing $rel"
        } elseif (-not $navigation[$featureIndex].ContainsKey($page)) {
          $fail += "docs/features/README.md does not link $rel"
        }
      }
    }
  } else {
    $fail += "Feature index missing docs/features/README.md"
  }

  # Numbered docs can now be reached through feature and shared guides.
  $reachable = @{}
  $pending = [System.Collections.Generic.Queue[string]]::new()
  $pending.Enqueue((Join-Path $rootDir 'README.md'))
  while ($pending.Count) {
    $page = $pending.Dequeue()
    if ($reachable.ContainsKey($page)) { continue }
    $reachable[$page] = $true
    if ($navigation.ContainsKey($page)) {
      foreach ($targetPage in $navigation[$page].Keys) { $pending.Enqueue($targetPage) }
    }
  }
  foreach ($f in Get-ChildItem -LiteralPath $docs -File -Filter "*.md" | Where-Object { $_.Name -match '^\d\d-' }) {
    if (-not $reachable.ContainsKey($f.FullName)) {
      $fail += "README.md cannot reach docs/$($f.Name)"
    }
  }
  return @{ Fail = $fail; Links = $links; Sections = $sections }
}

if ($SelfTest) {
  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("pod-check-docs-" + [Guid]::NewGuid().ToString("N"))
  $fence = '```'
  $files = [ordered]@{
    "README.md" = "| [a](docs/01-a.md) | [features](docs/features/README.md) | [missing](missing-root.md) |"
    "AGENTS.md" = "<!-- [hidden](docs/features/README.md) --> ![image](docs/features/README.md)"
    "crates/pod-protocol/src/protocol.rs" = "pub const PROTOCOL_VERSION: u32 = 7;"
    "docs/01-a.md" = @(
      "기준: 프로토콜 v7", "# Top", "# Top", "## See [a link](https://example.com)",
      '<a name="custom-id"></a>',
      "[duplicate](#top-1) [inline link in heading](#see-a-link) [explicit anchor](#custom-id)",
      "[missing heading](#absent) [missing top-level link](nope.md)",
      "<!-- [ignored](comment.md) -->"
    ) -join "`n"
    "docs/02-b.md" = "not in the README"
    "docs/03-c.md" = "기준: 프로토콜 v6"
    "docs/features/README.md" = "[good](complete/README.md) [rules](complete/AGENTS.md) [missing pair](no-rules/README.md) <!-- [unlisted](no-guide/AGENTS.md) -->"
    "docs/features/complete/README.md" = "[numbered](../../03-c.md) [return](../README.md)"
    "docs/features/complete/AGENTS.md" = "rules"
    "docs/features/no-rules/README.md" = "guide"
    "docs/features/no-guide/AGENTS.md" = "unlisted rules"
    "docs/20-x/README.md" = @(
      "Nested, not in the README. [ok](b.md) [up](../01-a.md#top) [dir](sub/) [space](my%20doc.md)",
      "[angle](<my doc.md>) [root](/README.md) [img](pic.png `"title`") ![img](pic.png)",
      "## Sec",
      "[web](https://example.com/x) [mail](mailto:x@example.com) [anchor](#sec)",
      "Code is skipped: ``[inline](gone-inline.md)``",
      "$fence",
      "[fenced](gone-fence.md)",
      "$fence",
      "[broken](missing.md) and [broken2](../99-none.md#x)"
    ) -join "`n"
    "docs/20-x/b.md" = "b"
    "docs/20-x/my doc.md" = "space"
    "docs/20-x/pic.png" = "png"
    "docs/20-x/sub/deep.md" = "기준: 프로토콜 v1 (nested docs keep their own version notes)`n[back](../b.md) [bad](../../nope/)"
  }
  $expect = @(
    "README.md cannot reach docs/02-b.md",
    "README.md links missing-root.md, which does not exist",
    "AGENTS.md does not link docs/features/README.md",
    "Feature documentation missing docs/features/no-rules/AGENTS.md",
    "Feature documentation missing docs/features/no-guide/README.md",
    "docs/features/README.md does not link docs/features/no-guide/AGENTS.md",
    "docs/01-a.md links #absent, which has no matching section",
    "docs/01-a.md links nope.md, which does not exist",
    "docs/03-c.md says protocol v6, code is v7",
    "docs/20-x/README.md links missing.md, which does not exist",
    "docs/20-x/README.md links ../99-none.md#x, which does not exist",
    "docs/20-x/sub/deep.md links ../../nope/, which does not exist"
  )
  try {
    foreach ($k in $files.Keys) {
      $path = Join-Path $tmp $k
      [void](New-Item -ItemType Directory -Force (Split-Path $path))
      Set-Content -LiteralPath $path $files[$k] -Encoding UTF8
    }
    $r = Test-Docs $tmp
  } finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
  $got = @($r.Fail | Sort-Object) -join " | "
  $want = @($expect | Sort-Object) -join " | "
  if ($got -cne $want -or $r.Links -ne 22 -or $r.Sections -ne 6) {
    Write-Output "SELFTEST FAIL: got [$got] ($($r.Links) paths, $($r.Sections) sections), want [$want] (22 paths, 6 sections)"; exit 1
  }
  Write-Output "check-docs selftest ok"
  exit 0
}

$r = Test-Docs (Resolve-Path $Root).Path
if ($r.Fail.Count -gt 0) { $r.Fail | ForEach-Object { Write-Output "FAIL: $_" }; exit 1 }
Write-Output "docs index ok ($($r.Links) relative paths, $($r.Sections) Markdown sections)"
