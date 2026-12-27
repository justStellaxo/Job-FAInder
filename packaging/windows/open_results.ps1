# Restrict UI Automation to the JobFINDER handle checked by smoke.window().
param(
    [Parameter(Mandatory = $true)][long] $WindowHandle,
    [switch] $ProfileSetup
)

$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Requires a disposable GitHub-hosted desktop'
}
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr] $WindowHandle)
if ($root.Current.Name -ne 'JobFINDER') { throw 'Unexpected window' }
$scope = [System.Windows.Automation.TreeScope]::Descendants
$pattern = [System.Windows.Automation.TogglePattern]::Pattern

# AccessKit populates its tree after a reader first connects. Reacquire nodes
# while the view changes. Names alone cannot distinguish headings from buttons.
function Get-VerifiedJobControl {
    param(
        [string] $Name,
        [System.Windows.Automation.ControlType] $Role,
        [bool] $Enabled = $true,
        [string] $ToggleState = ''
    )
    $byName = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $observed = 'missing'
    for ($i = 0; $i -lt 50; $i++) {
        try {
            foreach ($item in $root.FindAll($scope, $byName)) {
                $current = $item.Current
                $observed = '{0} enabled={1}' -f $current.ControlType.ProgrammaticName, $current.IsEnabled
                if ($null -ne $Role -and $current.ControlType.Id -ne $Role.Id) { continue }
                if ($current.IsEnabled -ne $Enabled) { continue }
                $toggle = $null
                if ($ToggleState) {
                    if (-not $item.TryGetCurrentPattern($pattern, [ref] $toggle)) { continue }
                    $state = $toggle.Current.ToggleState.ToString()
                    $observed += " toggle=$state"
                    if ($state -ne $ToggleState) { continue }
                }
                Write-Host "Windows UI Automation [$Name] $observed"
                return $toggle
            }
        } catch [System.Windows.Automation.ElementNotAvailableException] {
            # A node was replaced during the switch from Suche to Treffer.
        }
        Start-Sleep -Milliseconds 150
    }
    throw "UI Automation mismatch for [$Name], expected $($Role.ProgrammaticName) enabled=$Enabled toggle=$ToggleState, observed $observed"
}

$button = [System.Windows.Automation.ControlType]::Button
$edit = [System.Windows.Automation.ControlType]::Edit
$checkbox = [System.Windows.Automation.ControlType]::CheckBox
$combo = [System.Windows.Automation.ControlType]::ComboBox
if ($ProfileSetup) {
    $null = Get-VerifiedJobControl 'Profilname' $edit
    $null = Get-VerifiedJobControl 'Profil anlegen' $button
    $null = Get-VerifiedJobControl 'Suche' $button $true 'On'
    foreach ($name in @('Treffer', 'Bewerbungen', 'Lebenslauf')) {
        $null = Get-VerifiedJobControl $name $button $false
    }
    exit 0
}

# The published archive and the newly built ZIP must expose the same controls.
$null = Get-VerifiedJobControl 'Suche' $button $true 'On'
$null = Get-VerifiedJobControl 'Suchprofil' $combo
$null = Get-VerifiedJobControl 'Ort oder Region' $edit
if ($env:JOBFINDER_TEST_BUILT_ZIP -eq '1') {
    $options = Get-VerifiedJobControl 'Suchoptionen' $button $true 'Off'
    $options.Toggle()
    $null = Get-VerifiedJobControl 'Suchoptionen' $button $true 'On'
}
$null = Get-VerifiedJobControl 'Zielregion erforderlich' $checkbox $true 'Off'
$results = Get-VerifiedJobControl 'Treffer' $button $true 'Off'
$results.Toggle()
$null = Get-VerifiedJobControl 'Treffer' $button $true 'On'
Write-Host 'Windows UI Automation confirmed that Treffer is selected'
$null = Get-VerifiedJobControl 'Suche' $button $true 'Off'
$null = Get-VerifiedJobControl 'Filtern nach' $edit
$null = Get-VerifiedJobControl 'Statusfilter' $combo
if ($env:JOBFINDER_TEST_BUILT_ZIP -eq '1') {
    $filters = Get-VerifiedJobControl 'Weitere Filter' $button $true 'Off'
    $filters.Toggle()
    $null = Get-VerifiedJobControl 'Weitere Filter' $button $true 'On'
}
$null = Get-VerifiedJobControl 'Remote oder hybrid' $checkbox $true 'Off'
