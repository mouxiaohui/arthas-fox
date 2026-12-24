# Called by build.ps1 after configuring the Rust toolchain and working directory.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$jdk = @(($env:ARTHAS_FOX_JAVA_HOME ?? $env:STUDIO_JAVA_HOME), 'D:\Java\jdk21', $env:JAVA_HOME) |
    Where-Object { $_ -and (Test-Path -LiteralPath (Join-Path $_ 'bin\javac.exe')) } |
    Select-Object -First 1
$javac = if ($jdk) { Join-Path $jdk 'bin\javac.exe' } else { 'javac.exe' }
$classes = New-Item -ItemType Directory -Force 'target\demo'
$repo = Join-Path $HOME '.m2\repository'
$jars = @("$repo\com\alibaba\fastjson\1.2.83\fastjson-1.2.83.jar")
$jars += "$repo\com\alibaba\fastjson2\fastjson2\2.0.58\fastjson2-2.0.58.jar"
foreach ($module in 'annotations','core','databind') {
    $jars += "$repo\com\fasterxml\jackson\core\jackson-$module\2.19.2\jackson-$module-2.19.2.jar"
}
foreach ($module in 'beans','core','aop','context','expression','jcl') {
    $jars += "$repo\org\springframework\spring-$module\6.2.12\spring-$module-6.2.12.jar"
}
$libs = $env:ARTHAS_FOX_TEST_LIBS ?? $env:STUDIO_TEST_LIBS
$env:ARTHAS_FOX_TEST_CP = if ($libs) { "$classes;$libs" } else { "$classes;" + ($jars -join ';') }
& $javac -encoding UTF-8 -proc:none -d $classes.FullName -cp $env:ARTHAS_FOX_TEST_CP examples\StudioDemo.java examples\StudioSpring.java
cargo test --locked --features live-tests --test live_tests
