@echo off
setlocal EnableExtensions DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
title Radar PR39-R3 - Windows build
echo Radar PR39-R3 ^| v0.1.21 ^| Keep this window open until PASS or STOP.
if not exist "src\Cargo.lock" goto :unzip
if not exist "src\crates\radar-app\Cargo.toml" goto :unzip
if not exist "Play39.cs" goto :unzip
if not exist "reports\" mkdir "reports"
if not exist "run\data\" mkdir "run\data"
if not exist "reports\" goto :writefail
if not exist "run\data\" goto :writefail
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if defined CARGO_HOME set "PATH=%CARGO_HOME%\bin;%PATH%"
set "CARGO_TARGET_DIR=%CD%\target"
set "RADAR_SEAL_LIB_DIR="
set "RADAR_VERSION="
set "RADAR_MODELS=%CD%\run\no-external-defs"
set "CARGO_TERM_COLOR=never"
set "RUST_BACKTRACE=0"
set "RUST_LOG="
set "LOG=%CD%\reports\build.txt"
set "TESTLOG=%CD%\reports\tests.txt"
set "PS=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
set "FIND=%SystemRoot%\System32\findstr.exe"
>"%LOG%" echo PR39-R3 v0.1.21 a7f4423a0eb531f18d2597b91433851f8f9d87ba
if errorlevel 1 goto :writefail
>"%TESTLOG%" echo NOT RUN
if errorlevel 1 goto :writefail
>"run\status.txt" echo NOT READY
if errorlevel 1 goto :writefail
if not exist "%PS%" goto :tool
where rustc.exe >nul 2>nul || goto :rust
where cargo.exe >nul 2>nul || goto :rust
rustc.exe -vV >>"%LOG%" 2>&1 || goto :rust
"%FIND%" /l /c:"host: x86_64-pc-windows-msvc" "%LOG%" >nul || goto :rust
cargo.exe -V >>"%LOG%" 2>&1 || goto :rust
echo [1/3] Compiling the launcher...
set "CSC=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" set "CSC=%SystemRoot%\Microsoft.NET\Framework\v4.0.30319\csc.exe"
"%CSC%" /nologo /target:exe /platform:x64 /codepage:65001 /r:System.Windows.Forms.dll /out:run\Play39.exe Play39.cs >>"%LOG%" 2>&1
if errorlevel 1 goto :fail
pushd "src" || goto :fail
echo [2/3] Running mini window tests. The first build may take several minutes.
echo Live output and log: reports\tests.txt
set "PR39_LOG_FILE=%TESTLOG%"
type nul >"%TESTLOG%"
call :cargo test --locked -p radar-app mini -- --test-threads=1
if not "%errorlevel%"=="0" goto :testfail
for %%T in (
    mini_returns_to_the_bottom_until_dragged_elsewhere
    mini_expands_on_the_upper_monitor_even_when_more_of_it_would_land_below
    mini_hidden_window_folds_back_after_a_roster_arrives_during_a_drag
    mini_folds_between_battles_without_changing_the_layout
    mini_late_settlement_and_next_roster_while_minimized
) do (
    "%FIND%" /l /c:"%%T ... ok" "%TESTLOG%" >nul
    if errorlevel 1 (
        echo Missing successful test: %%T
        goto :testfail
    )
)
"%FIND%" /l /c:"test result: ok." "%TESTLOG%" >nul || goto :testfail
echo [3/3] Building the Windows test app with the msix feature...
echo Live output and log: reports\build.txt
set "PR39_LOG_FILE=%LOG%"
call :cargo build --locked -p radar-app --features msix
if not "%errorlevel%"=="0" goto :buildfail
popd
copy /y /b "target\debug\radar-app.exe" "run\RadarUI-only.exe" >nul || goto :fail
if not exist "run\Play39.exe" goto :fail
"run\Play39.exe" --check >>"%LOG%" 2>&1
if errorlevel 1 goto :fail
>"run\status.txt" echo READY PR39-R3 msix
"%FIND%" /x /l /c:"READY PR39-R3 msix" "run\status.txt" >nul || goto :writefail
echo PASS - Tests and build completed. Close other radar apps, then run 02_Play.cmd.
popd
pause
exit /b 0

:cargo
rem Only the two fixed argument lists above reach this subroutine.
"%PS%" -NoLogo -NoProfile -NonInteractive -Command "$utf8 = [Text.UTF8Encoding]::new($false); [Console]::OutputEncoding = $utf8; $rc = 1; try { $log = [IO.StreamWriter]::new($env:PR39_LOG_FILE,$true,$utf8); $log.AutoFlush = $true; & cargo.exe %* 2>&1 | ForEach-Object { $s = $_.ToString(); $log.WriteLine($s); [Console]::WriteLine($s) }; $rc = $LASTEXITCODE } catch { [Console]::Error.WriteLine($_.Exception.Message); $rc = 1 } finally { if ($log) { $log.Dispose() } }; exit $rc"
exit /b %errorlevel%

:unzip
echo STOP - Place both scripts next to Play39.cs and the src directory. Extract the full ZIP first.
goto :stop
:writefail
echo STOP - Cannot write to the test folder. Close other builds or use a new writable folder.
goto :stop
:tool
echo STOP - Windows PowerShell is missing.
goto :stop
:rust
echo STOP - Rust x64 MSVC and Cargo are required. See 00_Readme.txt and reports\build.txt.
goto :stop
:testfail
popd
echo STOP - Tests did not pass. Check reports\tests.txt.
goto :stop
:buildfail
popd
:fail
echo STOP - Build failed. Close running test apps and check reports\build.txt.
if exist "%LOG%" "%PS%" -NoProfile -NonInteractive -Command "Get-Content -Encoding UTF8 -LiteralPath $env:LOG -Tail 15"
:stop
popd
pause
exit /b 1
