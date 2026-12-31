; Avisa antes do download do Microsoft WebView2.
; A Section é declarada direto aqui (fora de macro) para rodar antes da seção WebView2 do Tauri.
; Este arquivo é incluído antes das definições do modelo, por isso usa apenas literais.

!include LogicLib.nsh
!include x64.nsh
!include FileFunc.nsh

Section "-AvisoWebView2"
  Push $R0
  Push $R1

  ; Em atualizações (/UPDATE) não há aviso.
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${If} ${Errors}
    StrCpy $R0 ""
    ${If} ${RunningX64}
      ReadRegStr $R0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
    ${Else}
      ReadRegStr $R0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
    ${EndIf}
    ${If} $R0 == ""
      ReadRegStr $R0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
    ${EndIf}

    ${If} $R0 == ""
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "Para executar o BiblioBook é necessário baixar o Microsoft WebView2.$\r$\n$\r$\nÉ preciso estar conectado à internet.$\r$\n$\r$\nClique em OK para baixar ou em Cancelar para interromper a instalação." /SD IDOK IDOK +2
      Abort
    ${EndIf}
  ${EndIf}
  ClearErrors

  Pop $R1
  Pop $R0
SectionEnd
