@echo off
rem Builds Imago on Windows, installing what is missing first; arguments pass to build.ps1 (--debug, --run, --no-build).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" %*
