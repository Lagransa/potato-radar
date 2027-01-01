@echo off
setlocal EnableExtensions DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
title Radar PR39-R3 - v0.1.21 - Play
if not exist "run\Play39.exe" goto :missing
if not exist "run\RadarUI-only.exe" goto :missing
if not exist "run\status.txt" goto :missing
"%SystemRoot%\System32\findstr.exe" /x /l /c:"READY PR39-R3 msix" "run\status.txt" >nul 2>nul || goto :missing
if not exist "run\data\" mkdir "run\data"
if not exist "run\data\" goto :missing
echo LIVE - Select an official v0.1.21 or v0.1.20 radar-app.exe, then WorldOfWarships.exe.
"run\Play39.exe" --live
if not "%errorlevel%"=="0" goto :fail
popd
pause
exit /b 0
:missing
echo STOP - Extract the complete Windows ZIP, or run 01_Build.cmd in the source kit until PASS.
:fail
popd
pause
exit /b 1
