@echo off
rem Builds Imago on Windows; arguments pass to build.ps1 (--deps, --debug, --run).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" %*
