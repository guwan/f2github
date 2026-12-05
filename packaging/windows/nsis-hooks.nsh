; NSIS hooks for f2github
; Helper is an external binary installed alongside the app. It requests
; administrator privileges via its embedded manifest; the UI itself does not.

!macro f2github_pre_install
  DetailPrint "Installing f2github helper sidecar"
!macroend

!macro f2github_post_install
  DetailPrint "f2github installed. Schedule tasks are registered on first enable in Settings."
!macroend
