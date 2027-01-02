@echo off
if "%~1"=="" (
  start "" "%~dp0static version\index.html"
  exit /b
)
python "%~dp0serve.py" %*
if errorlevel 1 pause
