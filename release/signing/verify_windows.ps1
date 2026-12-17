# Checks the Authenticode signature of each Windows command:
#
#     pwsh -File release/signing/verify_windows.ps1 <file>...
#
# Each file must answer Get-AuthenticodeSignature with Status Valid, a signer, and a timestamp
# authority's countersignature, so the signature outlives the certificate. The status, the
# signer and the timestamp authority are printed; any other answer exits 1.
param(
    [Parameter(Mandatory = $true, ValueFromRemainingArguments = $true)]
    [string[]] $Path
)
$ErrorActionPreference = 'Stop'
$failed = 0
foreach ($file in $Path) {
    $sig = Get-AuthenticodeSignature -LiteralPath $file
    $signer = if ($sig.SignerCertificate) { $sig.SignerCertificate.Subject } else { 'none' }
    $stamper = if ($sig.TimeStamperCertificate) { $sig.TimeStamperCertificate.Subject } else { 'none' }
    Write-Output "${file}: Status $($sig.Status); signer $signer; timestamp $stamper"
    if ($sig.Status -ne 'Valid') {
        Write-Output "ERROR: ${file}: the signature's status is $($sig.Status): $($sig.StatusMessage)"
        $failed++
    } elseif (-not $sig.SignerCertificate) {
        Write-Output "ERROR: ${file}: no signer"
        $failed++
    } elseif (-not $sig.TimeStamperCertificate) {
        Write-Output "ERROR: ${file}: the signature carries no timestamp"
        $failed++
    }
}
if ($failed -gt 0) { exit 1 }
