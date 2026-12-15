; Xoriguer · instal·lador de Tauri que substitueix la versió d'Electron sense perdre res.
; Original: Xoriguer-Eines/comu/tauri/plantilla/hooks.nsh (genera.py hi posa el nom del producte i de la drecera d'Electron).
; - Abans d'instal·lar: si hi ha la versió d'Electron, la desinstal·la en silenci i espera que acabi. Les dades no
;   s'esborren (són a %APPDATA% i el programa nou les passa el primer cop que s'obre).
; - L'avís de versió nova d'Electron executa l'instal·lador amb «/S --force-run»: en acabar, torna a obrir el programa.

!macro XoriguerTreuElectron ARREL
  StrCpy $R1 0
  ${Do}
    EnumRegKey $R2 ${ARREL} "Software\Microsoft\Windows\CurrentVersion\Uninstall" $R1
    ${If} $R2 == ""
      ${Break}
    ${EndIf}
    ; el desinstal·lador d'Electron, de la línia «"C:\...\Uninstall <nom>.exe" /currentuser» (InstallLocation sovint és buit)
    ReadRegStr $R4 ${ARREL} "Software\Microsoft\Windows\CurrentVersion\Uninstall\$R2" "UninstallString"
    StrCpy $R5 ""
    StrCpy $R8 $R4 1
    ${If} $R8 == '"'
      StrCpy $R4 $R4 "" 1
      StrCpy $R9 0
      ${Do}
        StrCpy $R8 $R4 1 $R9
        ${If} $R8 == '"'
        ${OrIf} $R8 == ""
          ${Break}
        ${EndIf}
        IntOp $R9 $R9 + 1
      ${Loop}
      StrCpy $R5 $R4 $R9
    ${EndIf}
    ${GetParent} $R5 $R7
    ${If} $R5 != ""
    ${AndIf} $R5 == "$R7\Uninstall Xoriguer PConfigurador.exe"
    ${AndIf} ${FileExists} $R5
      DetailPrint "Traient la versió anterior ($R7)"
      ${If} "${ARREL}" == "HKLM"
        ; instal·lada per a tots els usuaris: cal permís d'administrador
        ExecShellWait "runas" "$R5" "/allusers /S" SW_HIDE
      ${Else}
        ExecWait '"$R5" /currentuser /S'
      ${EndIf}
      ; el desinstal·lador de NSIS es copia a una carpeta temporal i torna de seguida: esperem que acabi (màx. 60 s)
      StrCpy $R6 0
      ${Do}
        ReadRegStr $R7 ${ARREL} "Software\Microsoft\Windows\CurrentVersion\Uninstall\$R2" "DisplayName"
        ${If} $R7 == ""
        ${OrIf} $R6 >= 120
          ${Break}
        ${EndIf}
        Sleep 500
        IntOp $R6 $R6 + 1
      ${Loop}
      Delete "$DESKTOP\Xoriguer PConfigurador.lnk"
      ${Break}
    ${EndIf}
    IntOp $R1 $R1 + 1
  ${Loop}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro XoriguerTreuElectron HKCU
  !insertmacro XoriguerTreuElectron HKLM
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${GetParameters} $R6
  ClearErrors
  ${GetOptions} $R6 "--force-run" $R7
  ${IfNot} ${Errors}
    ${If} ${Silent}
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
    ${EndIf}
  ${EndIf}
!macroend
