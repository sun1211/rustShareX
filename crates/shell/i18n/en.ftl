# Shell strings (English source). Dotted keys use hyphens here: `common.ok` is `common-ok`.
# The button labels are chosen at run time from the answer or action (`label_key` in prompts.rs).
# dynamic: common.
# dynamic: dialog.error.
# The confirmation of a forced command is asked for by `sx-shell-core` through `NEEDS_FORCE_KEY`.
# dynamic: dialog.needsForce.
# The About and start screen texts are chosen at run time from their section and state tables.
# dynamic: about.
# dynamic: dialog.trust.
# dynamic: start.
app-name = ShareX
common-ok = OK
common-cancel = Cancel
common-abort = Abort
common-retry = Retry
common-ignore = Ignore
common-yes = Yes
common-no = No
common-tryAgain = Try again
common-continue = Continue
common-quit = Quit
common-close = Close
common-copyAll = Copy all
common-dismiss = Dismiss
common-notifications = Notifications
escape-title = Exit and cancel?
escape-message = Do you want to exit and cancel what you are doing now?
dialog-input-title = Input
dialog-output-title = Output
dialog-error-title = Error
dialog-error-heading = An error occurred
dialog-error-hint = Review the details below or use the available support options.
dialog-error-sendBugReport = Send bug report
dialog-error-openLogFile = Open log file
dialog-parserSelect-title = Select
dialog-email-title = Send email
dialog-email-to = To email
dialog-email-subject = Subject
dialog-email-subjectPlaceholder = Email subject
dialog-email-message = Message
dialog-email-send = Send
dialog-youtube-title = YouTube video options
dialog-youtube-videoTitle = Title
dialog-youtube-titlePlaceholder = Video title
dialog-youtube-description = Description
dialog-youtube-visibility = Visibility
dialog-youtube-public = Public
dialog-youtube-unlisted = Unlisted
dialog-youtube-private = Private
dialog-trust-title = Server identity
dialog-trust-verifyTitle = Verify the server
dialog-trust-changedTitle = The server's identity changed
dialog-trust-certificate = certificate
dialog-trust-hostKey = host key
dialog-trust-firstRisk = ShareX has not connected to this server before. Check that the { $what } fingerprint matches the one your server administrator gave you.
dialog-trust-changedRisk = The { $what } is not the one ShareX saw before. This happens when the server was reinstalled or its { $what } renewed, but it can also mean someone is intercepting the connection. Continue only if you expected this change.
dialog-trust-host = Host
dialog-trust-port = Port
dialog-trust-fingerprint = Fingerprint (SHA-256)
dialog-trust-pinned = Previously trusted
dialog-trust-subject = Subject
dialog-trust-issuer = Issuer
dialog-trust-validity = Valid
dialog-trust-validRange = { $from } to { $to }
dialog-trust-cancel = Cancel upload
dialog-trust-continue = Trust and continue
dialog-needsForce-message = Tasks are still running or changes are unsaved. Do you want to continue anyway?
about-title = ShareX
about-version = Version
about-commit = Commit
about-platform = Platform
about-copyright = Copyright © 2007–{ $year } ShareX Team
about-checking = Checking for updates...
about-checking-label = Checking for updates
about-update-failed = Update check failed.
about-up-to-date = ShareX is up to date.
about-new-version = A newer version of ShareX is available
about-team = Team
about-links = Links
start-version = ShareX 21
start-welcome = Welcome to ShareX
start-tagline = Capture, edit and share anything your way.
start-capture = Capture
start-capture-text = Screenshots, recording, scrolling
start-workflows = Workflows
start-workflows-text = Hotkeys, effects, destinations
start-tools = Tools
start-tools-text = Editor, OCR, QR, color picker
start-hero-note = Open source • Built for { $os }
start-title = Make ShareX yours
start-subtitle = Choose how the app should look and feel.
start-language = Language
start-language-automatic = Automatic
start-startup = Run ShareX when { $os } starts
start-startup-task-manager = Startup has been disabled in Task Manager
start-startup-system-settings = Startup has been disabled in the system settings
start-startup-disabled-policy = Startup has been disabled by your organization
start-startup-enabled-policy = Startup has been enabled by your organization
start-follow-theme = Follow system theme
start-theme = Theme
start-theme-dark = Dark
start-theme-light = Light
start-follow-accent = Follow system accent color
start-accent = Accent color
start-note = You can change these options anytime in Application settings.
start-get-started = Get started
