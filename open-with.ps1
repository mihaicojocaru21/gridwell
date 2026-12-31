# Lists Gridwell, Pagewell and Slidewell under "Open with" for the current user. Default apps stay as they are.
# Run it again if the apps are moved. "open-with.ps1 -Remove" takes them off the list.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$classes = 'HKCU:\Software\Classes'
$apps = @(
    @{ Name = 'Gridwell';  Kind = 'Excel workbook';          Types = 'xlsx', 'xlsm', 'csv', 'tsv' }
    @{ Name = 'Pagewell';  Kind = 'Word document';           Types = 'docx', 'docm', 'dotx' }
    @{ Name = 'Slidewell'; Kind = 'PowerPoint presentation'; Types = 'pptx', 'potx', 'ppsx' }
)
foreach ($a in $apps) {
    $id = "$($a.Name).File"
    $key = "$classes\$id"
    if ($Remove) {
        foreach ($t in $a.Types) {
            $list = "$classes\.$t\OpenWithProgids"
            if (Test-Path $list) { Remove-ItemProperty $list -Name $id -ErrorAction SilentlyContinue }
        }
        if (Test-Path $key) { Remove-Item $key -Recurse }
        "$($a.Name): removed"
        continue
    }
    $exe = Join-Path $PSScriptRoot "$($a.Name).exe"
    if (-not (Test-Path $exe)) { "$($a.Name): $exe was not found, skipped"; continue }
    foreach ($k in 'Application', 'DefaultIcon', 'shell\open\command') { $null = New-Item "$key\$k" -Force }
    Set-Item $key $a.Kind
    Set-ItemProperty "$key\Application" ApplicationName $a.Name
    Set-ItemProperty "$key\Application" ApplicationIcon "$exe,0"
    Set-Item "$key\DefaultIcon" "$exe,0"
    Set-Item "$key\shell\open\command" "`"$exe`" `"%1`""
    foreach ($t in $a.Types) {
        $list = "$classes\.$t\OpenWithProgids"
        # Without -Force on an existing key, so other apps' entries stay.
        if (-not (Test-Path $list)) { $null = New-Item $list -Force }
        $null = New-ItemProperty $list -Name $id -PropertyType String -Value '' -Force
    }
    "$($a.Name): added for $($a.Types -join ', ')"
}
# Tells File Explorer that the lists changed.
Add-Type -Namespace Win -Name Shell -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);'
[Win.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
