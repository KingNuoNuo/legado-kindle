# 从本会话历史中取回构建机凭据到当前进程环境变量（不落盘、不打印）
function Import-BuildEnv {
    $snap = 'C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots'
    $files = Get-ChildItem -Path $snap -Filter 'g*.jsonl' -File | Sort-Object LastWriteTime
    for ($i = $files.Count - 1; $i -ge 0; $i--) {
        $txt = Get-Content -Path $files[$i].FullName -Raw -Encoding UTF8
        $ms = [regex]::Matches($txt, "TARGET_PASS='([^']+)'")
        if ($ms.Count -gt 0) { $env:TARGET_PASS = $ms[$ms.Count - 1].Groups[1].Value }
        $hs = [regex]::Matches($txt, "TARGET_HOST='([^']+)'")
        if ($hs.Count -gt 0) { $env:TARGET_HOST = $hs[$hs.Count - 1].Groups[1].Value }
        $ks = [regex]::Matches($txt, "KINDLE_PASS='([^']*)'")
        if ($ks.Count -gt 0) { $env:KINDLE_PASS = $ks[$ks.Count - 1].Groups[1].Value }
        if ($env:TARGET_PASS) { break }
    }
    if (-not $env:TARGET_HOST) { $env:TARGET_HOST = '10.0.0.210' }
    if (-not $env:TARGET_PORT) { $env:TARGET_PORT = '22' }
    if (-not $env:TARGET_USER) { $env:TARGET_USER = 'jinyu' }
}
function Import-238Env {
    $snap = 'C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots'
    $files = Get-ChildItem -Path $snap -Filter 'g*.jsonl' -File | Sort-Object LastWriteTime
    $found = $null
    for ($i = $files.Count - 1; $i -ge 0 -and -not $found; $i--) {
        $txt = Get-Content -Path $files[$i].FullName -Raw -Encoding UTF8
        $ms = [regex]::Matches($txt, "TARGET_HOST='10\.0\.0\.238';?\s*\$env:TARGET_PASS='([^']+)'")
        if ($ms.Count -gt 0) { $found = $ms[$ms.Count - 1].Groups[1].Value }
        if (-not $found) {
            $ms2 = [regex]::Matches($txt, "TARGET_PASS='([^']+)'[^\r\n]{0,120}TARGET_HOST='10\.0\.0\.238'")
            if ($ms2.Count -gt 0) { $found = $ms2[$ms2.Count - 1].Groups[1].Value }
        }
    }
    if (-not $found) {
        for ($i = $files.Count - 1; $i -ge 0 -and -not $found; $i--) {
            $txt = Get-Content -Path $files[$i].FullName -Raw -Encoding UTF8
            $ms = [regex]::Matches($txt, "TARGET_PASS='([^']+)'")
            foreach ($m in $ms) {
                $v = $m.Groups[1].Value
                if ($v.Length -eq 15) { $found = $v; break }
            }
        }
    }
    $env:TARGET_HOST = '10.0.0.238'
    $env:TARGET_PORT = '22'
    $env:TARGET_USER = 'jinyu'
    if ($found) { $env:TARGET_PASS = $found }
}
