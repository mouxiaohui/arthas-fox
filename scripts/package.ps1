# Run from build.ps1 after cargo build --release. Only distribute the files listed here.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$metadata = cargo metadata --locked --format-version 1 --no-deps | ConvertFrom-Json
$version = $metadata.packages[0].version
$binary = Join-Path $metadata.target_directory 'release\arthas-fox.exe'
$dist = New-Item -ItemType Directory -Force dist
$archive = Join-Path $dist.FullName "ArthasFox-$version-win-x64.zip"
if (Test-Path -LiteralPath $archive) { throw "同版本压缩包已存在，已保留原文件 $archive" }

$files = [ordered]@{
    'ArthasFox.exe' = $binary
    'README.md' = 'README.md'
    'assets/arthas-fox.svg' = 'assets/arthas-fox.svg'
    'LICENSE-LUCIDE' = 'LICENSE-LUCIDE'
    'examples/demo.json' = 'examples/demo.json'
    'examples/paipai.json' = 'examples/paipai.json'
    'examples/StudioDemo.java' = 'examples/StudioDemo.java'
    'examples/StudioSpring.java' = 'examples/StudioSpring.java'
}
$temp = Join-Path $dist.FullName "$([guid]::NewGuid()).zip.tmp"
$zip = [IO.Compression.ZipFile]::Open($temp, [IO.Compression.ZipArchiveMode]::Create)
try {
    try {
        foreach ($entry in $files.GetEnumerator()) {
            $source = (Get-Item -LiteralPath $entry.Value).FullName
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $source, $entry.Key) | Out-Null
        }
    } finally {
        $zip.Dispose()
    }
    [IO.File]::Move($temp, $archive)
    Write-Host "已生成 $archive"
} finally {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp }
}
