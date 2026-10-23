param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('Add', 'Remove')]
    [string]$Action,

    [Parameter(Mandatory = $true)]
    [string]$Directory
)

$ErrorActionPreference = 'Stop'

try {
    $target = [System.IO.Path]::GetFullPath($Directory).TrimEnd('\')
    $current = [System.Environment]::GetEnvironmentVariable('Path', 'User')
    if ($null -eq $current) {
        $current = ''
    }

    $entries = [System.Collections.Generic.List[string]]::new()
    if ($current.Length -gt 0) {
        foreach ($entry in $current.Split(';')) {
            [void]$entries.Add($entry)
        }
    }

    if ($Action -eq 'Add') {
        $alreadyPresent = $false
        foreach ($entry in $entries) {
            if ([string]::Equals($entry.Trim().TrimEnd('\'), $target, [System.StringComparison]::OrdinalIgnoreCase)) {
                $alreadyPresent = $true
                break
            }
        }
        if (-not $alreadyPresent) {
            [void]$entries.Add($target)
        }
    }
    else {
        for ($index = $entries.Count - 1; $index -ge 0; $index--) {
            if ([string]::Equals($entries[$index].Trim().TrimEnd('\'), $target, [System.StringComparison]::OrdinalIgnoreCase)) {
                [void]$entries.RemoveAt($index)
            }
        }
    }

    $updated = [string]::Join(';', $entries.ToArray())
    if (-not [string]::Equals($current, $updated, [System.StringComparison]::Ordinal)) {
        [System.Environment]::SetEnvironmentVariable('Path', $updated, 'User')

        $null = Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AIHubEnvironmentNotification
{
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr SendMessageTimeout(
        IntPtr hWnd, uint message, UIntPtr wParam, string lParam,
        uint flags, uint timeout, out UIntPtr result);
}
'@
        $result = [UIntPtr]::Zero
        [void][AIHubEnvironmentNotification]::SendMessageTimeout(
            [IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, 'Environment', 0x0002, 5000, [ref]$result)
    }
}
catch {
    [Console]::Error.WriteLine("Could not update the current user's PATH: {0}", $_.Exception.Message)
    exit 1
}
