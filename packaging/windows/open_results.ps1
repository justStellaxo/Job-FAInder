# Restrict UI Automation to the JobFINDER handle checked by smoke.window().
param([Parameter(Mandatory = $true)][long] $WindowHandle)

$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Requires a disposable GitHub-hosted desktop'
}
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr] $WindowHandle)
if ($root.Current.Name -ne 'JobFINDER') { throw 'Unexpected window' }
$byName = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::NameProperty, 'Treffer')
$scope = [System.Windows.Automation.TreeScope]::Descendants
$pattern = [System.Windows.Automation.TogglePattern]::Pattern

# AccessKit populates its tree after a reader first connects. Only the
# navigation button exposes a Toggle pattern with this name.
function Get-ResultsButton {
    foreach ($item in $root.FindAll($scope, $byName)) {
        $toggle = $null
        if ($item.Current.IsEnabled -and $item.TryGetCurrentPattern($pattern, [ref] $toggle)) {
            return $toggle
        }
    }
}

for ($i = 0; $i -lt 50; $i++) {
    $button = Get-ResultsButton
    if ($button) { break }
    Start-Sleep -Milliseconds 150
}
if (-not $button) { throw 'No enabled Treffer button in the accessibility tree' }
if ($button.Current.ToggleState -ne 'Off') { throw 'Expected to start on Suche' }
$button.Toggle()
for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 150
    $button = Get-ResultsButton
    if ($button -and $button.Current.ToggleState -eq 'On') {
        Write-Host 'Windows UI Automation confirmed that Treffer is selected'
        exit 0
    }
}
throw 'Treffer did not become the active view'
