[CmdletBinding()]
param(
    [string]$OutputPath,
    [string]$Size = '4096x2304'
)

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}

if (-not $OutputPath) {
    $root = Split-Path -Parent $PSScriptRoot
    $OutputPath = Join-Path $root 'legado-kindle-cover.jpg'
}

$apiKey = $env:SENSENOVA_API_KEY
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    Write-Host 'Missing SENSENOVA_API_KEY. Enter your SenseNova API Key in the private field before running.'
    exit 2
}

$logoBase64 = @'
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
'@
$logoBase64 = ($logoBase64 -replace '\s', '')

$prompt = @'
Turn the uploaded square logo into a complete 16:9 widescreen landscape cover for the open-source project “legado-kindle”, a native e-ink reading app for Kindle. Use the uploaded icon as the brand foundation: keep its charcoal, paper-white and coral color language and its white “阅读” calligraphy as recognizable brand DNA, and transform the open-book-and-bookmark emblem into the hero of a bold, contemporary editorial-tech cover. Replace the icon's version badge with the new project typography described below.

Composition: deep matte charcoal background with fine warm e-ink paper grain. On the right half, a sleek black Kindle e-reader tilted in a gentle three-quarter view, its grayscale screen showing an elegant minimal reading interface with crisp serif text and quiet whitespace. Rising out of the screen is a sculptural open-book emblem made of layered warm-white paper, adapted from the uploaded emblem, carrying the white “阅读” calligraphy as a crisp three-dimensional detail, with one vivid coral-red ribbon bookmark falling from its center. Soft directional studio lighting from the upper left, subtle rim light along the device edge, tactile paper fibers and realistic layered shadows.

On the left half, a confident typographic lockup with generous margins: a small coral uppercase overline “OPEN SOURCE E-READER” with wide letter spacing; the main title “legado-kindle” in very large, bold, clean white lowercase sans-serif; beneath it, the Chinese line “把开源阅读装进墨水屏” in medium-weight warm-white sans-serif; a short coral rule; and a small quiet footer line “TXT / EPUB · 本地阅读 · 原生墨水屏” in muted light gray.

Keep the hierarchy crisp, modern, premium and uncluttered, with strong contrast and clear legibility. Render every quoted text block exactly as written.
'@

$payload = @{
    model           = 'sensenova-u1.6-lite'
    prompt          = $prompt
    images          = @(@{ image_url = 'data:image/png;base64,' + $logoBase64 })
    size            = $Size
    n               = 1
    watermark       = $false
    response_format = 'b64_json'
    output_format   = 'jpeg'
    prompt_extend   = $false
    self_correction = $true
} | ConvertTo-Json -Depth 8 -Compress

$uri = 'https://token.sensenova.cn/v1/images/edits'
$bodyBytes = [System.Text.Encoding]::UTF8.GetBytes($payload)
$headers = @{ Authorization = "Bearer $apiKey" }

Write-Host "Calling SenseNova U1.6 Lite ($Size) with the original Legado logo as reference..."
$sw = [System.Diagnostics.Stopwatch]::StartNew()
try {
    $response = Invoke-RestMethod -Method Post -Uri $uri -Headers $headers -ContentType 'application/json; charset=utf-8' -Body $bodyBytes -TimeoutSec 600
}
catch {
    $status = $null
    $detail = $_.Exception.Message
    if ($_.Exception.Response) {
        try { $status = [int]$_.Exception.Response.StatusCode } catch {}
    }
    if ($_.ErrorDetails -and $_.ErrorDetails.Message) {
        $detail = $_.ErrorDetails.Message
    }
    if ($detail) {
        $detail = [regex]::Replace([string]$detail, 'sk-[A-Za-z0-9_\-]+', 'sk-***')
    }
    if ($status) { Write-Host "SenseNova API request failed (HTTP $status)." } else { Write-Host 'SenseNova API request failed.' }
    Write-Host $detail
    exit 1
}
$sw.Stop()

$item = @($response.data)[0]
if (-not $item) {
    Write-Host 'SenseNova returned no image data.'
    exit 1
}

$outDir = Split-Path -Parent $OutputPath
if ($outDir -and -not (Test-Path -LiteralPath $outDir)) {
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
}

if ($item.b64_json) {
    $imageBytes = [Convert]::FromBase64String($item.b64_json)
    [System.IO.File]::WriteAllBytes($OutputPath, $imageBytes)
} elseif ($item.url) {
    Invoke-WebRequest -UseBasicParsing -Uri $item.url -OutFile $OutputPath -TimeoutSec 120
} else {
    Write-Host 'SenseNova response contained neither b64_json nor url.'
    exit 1
}

$file = Get-Item -LiteralPath $OutputPath
Write-Host "SUCCESS: cover saved -> $($file.FullName)"
Write-Host "Model: sensenova-u1.6-lite | Requested size: $Size | Returned size: $($response.size) | Format: $($response.output_format) | Bytes: $($file.Length) | Elapsed: $([math]::Round($sw.Elapsed.TotalSeconds, 1))s"
if ($response.usage) {
    Write-Host "Usage: $($response.usage | ConvertTo-Json -Compress -Depth 6)"
}
exit 0
