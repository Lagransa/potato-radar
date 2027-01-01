@echo off
setlocal EnableExtensions DisableDelayedExpansion
chcp 65001 >nul
pushd "%~dp0" || exit /b 1
title PR 39 R2 - v0.1.20 - Live UI
if not exist "run\Play39.exe" goto :missing
if not exist "run\radar-app.exe" goto :missing
if not exist "run\data\" mkdir "run\data"
if not exist "run\data\" goto :missing
"%SystemRoot%\System32\findstr.exe" /x /l /c:"READY PR39-R2 msix" "run\status.txt" >nul 2>nul || goto :missing
run\Play39.exe
if errorlevel 1 goto :fail
popd
pause
exit /b 0
:missing
echo 请重新完整解压 Windows 测试包，再双击 02_Play.cmd。
:fail
popd
pause
exit /b 1
