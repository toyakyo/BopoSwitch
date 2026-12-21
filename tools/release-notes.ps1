# Writes the Markdown body of a GitHub release: the CHANGELOG entries since the previous release,
# the requirements, and the SHA-256 of each asset. Used by .github/workflows/release.yml.
param(
    [Parameter(Mandatory)][string]$Version,
    [string]$Previous = '',
    [Parameter(Mandatory)][string[]]$Assets,
    [Parameter(Mandatory)][string]$OutFile
)
$ErrorActionPreference = 'Stop'

$changes = [System.Collections.Generic.List[string]]::new()
$take = $false
foreach ($line in Get-Content (Join-Path $PSScriptRoot '..\CHANGELOG.md') -Encoding utf8) {
    if ($line -match '^## (\d+\.\d+\.\d+)') {
        $entry = [version]$Matches[1]
        # Without a previous release only this version's entry is used.
        $take = $entry -le [version]$Version -and ($(if ($Previous) { $entry -gt [version]$Previous } else { $entry -eq [version]$Version }))
        if ($take) { $changes.Add("#### $($Matches[1])") }
        continue
    }
    if ($take -and $line.Trim()) { $changes.Add($line) }
}
if ($changes.Count -eq 0) { throw "CHANGELOG.md has no entry for $Version" }

$body = [System.Collections.Generic.List[string]]::new()
$body.Add("在英文模式下不小心打出注音（例如 ``su3cl3``）時，自動把微軟注音切回中文，刪掉亂碼並重打成中文（「你好」）。")
$body.Add("")
$body.Add("### 下載與使用")
$body.Add("下載下面的 zip，解壓縮後直接執行 ``BopoSwitch.exe``，不需另外安裝任何元件。右下角托盤會出現圖示。")
$body.Add("")
$body.Add("### 使用須知")
$body.Add("- Windows 10／11（x64），搭配微軟注音、標準（大千）鍵盤配置。")
$body.Add("- 按鍵只暫存在記憶體，不寫入磁碟、不記錄、不連網。")
$body.Add("- 目前沒有程式碼簽章，Windows SmartScreen 可能顯示警告；因為需要監聽鍵盤，部分防毒軟體也可能提出警示。")
$body.Add("- 遇到問題歡迎到 [Issues](https://github.com/toyakyo/BopoSwitch/issues) 回報。")
$body.Add("")
$body.Add("### 更新內容")
$body.AddRange($changes)
$body.Add("")
$body.Add("### SHA-256")
foreach ($asset in $Assets) {
    $body.Add("``$(Split-Path $asset -Leaf)``")
    $body.Add("``$((Get-FileHash $asset -Algorithm SHA256).Hash)``")
    $body.Add("")
}
Set-Content -Path $OutFile -Value $body -Encoding utf8
