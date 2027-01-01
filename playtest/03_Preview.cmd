@echo off
setlocal EnableExtensions DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
title Radar PR39-R3 - v0.1.21 - Preview
if not exist "run\Play39.exe" goto :missing
if not exist "run\RadarUI-only.exe" goto :missing
if not exist "run\status.txt" goto :missing
"%SystemRoot%\System32\findstr.exe" /x /l /c:"READY PR39-R3 msix" "run\status.txt" >nul 2>nul || goto :missing
if not exist "run\data\" mkdir "run\data"
if not exist "run\data\" goto :missing
echo PREVIEW - Public backend. Do not use this mode to judge live predictions.
"run\Play39.exe" --preview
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
