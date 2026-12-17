# Checks the Authenticode signature of each Windows command:
#
#     pwsh -File release/signing/verify_windows.ps1 -Signer <common name> <file>...
#
# Each file must answer Get-AuthenticodeSignature with Status Valid, a signer whose common name is
# exactly the one the release names, and a timestamp authority's countersignature, so the
# signature outlives the certificate. The status, the signer and the timestamp authority are
# printed; any other answer exits 1. Written for Windows PowerShell 5.1 and PowerShell 7 alike.
param(
    [Parameter(Mandatory = $true)]
    [string] $Signer,
    [Parameter(Mandatory = $true, ValueFromRemainingArguments = $true)]
    [string[]] $Path
)
$ErrorActionPreference = 'Stop'
if (-not $Signer) {
    Write-Output 'ERROR: no signer name to judge the signatures by'
    exit 1
}
$failed = 0
foreach ($file in $Path) {
    $sig = Get-AuthenticodeSignature -LiteralPath $file
    $name = 'none'
    if ($sig.SignerCertificate) {
        $name = $sig.SignerCertificate.GetNameInfo('SimpleName', $false)
    }
    $stamper = 'none'
    if ($sig.TimeStamperCertificate) {
        $stamper = $sig.TimeStamperCertificate.Subject
    }
    Write-Output "${file}: Status $($sig.Status); signer $name; timestamp $stamper"
    if ($sig.Status -ne 'Valid') {
        Write-Output "ERROR: ${file}: the signature's status is $($sig.Status): $($sig.StatusMessage)"
        $failed++
    } elseif (-not $sig.SignerCertificate) {
        Write-Output "ERROR: ${file}: no signer"
        $failed++
    } elseif ($name -cne $Signer) {
        Write-Output "ERROR: ${file}: signed by '$name', not by '$Signer'"
        $failed++
    } elseif (-not $sig.TimeStamperCertificate) {
        Write-Output "ERROR: ${file}: the signature carries no timestamp"
        $failed++
    }
}
if ($failed -gt 0) { exit 1 }
exit 0
