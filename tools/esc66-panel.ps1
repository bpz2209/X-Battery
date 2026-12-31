#requires -Version 5.1
# ESC66 图形控制台：X-Battery 的 ESC66/HFD801KJC 配置前端（WinForms，无额外依赖）。
# 所有硬件写入都通过 `x-battery.exe esc66 ...`，UI 只负责状态展示和参数收集。
[CmdletBinding()]
param([string]$Exe)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

$root = Split-Path -Parent $PSScriptRoot
if (-not $Exe) {
    $candidates = @(
        (Join-Path $root 'x-battery.exe'),
        (Join-Path $root 'target\release\x-battery.exe'),
        (Join-Path $root 'target\debug\x-battery.exe'),
        (Join-Path (Split-Path $root -Parent) 'target\release\x-battery.exe')
    )
    $Exe = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}
if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) {
    [System.Windows.Forms.MessageBox]::Show('找不到 x-battery.exe。请先在仓库根目录构建，或运行：powershell -File tools\esc66-panel.ps1 -Exe <路径>', 'ESC66 控制台') | Out-Null
    exit 1
}

function Quote-Arg([string]$s) {
    if ($s -match '[\s"]') { return '"' + ($s -replace '"', '\"') + '"' }
    return $s
}
function Invoke-Esc66([string[]]$EscArgs) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.Arguments = 'esc66 ' + (($EscArgs | ForEach-Object { Quote-Arg $_ }) -join ' ')
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $p = New-Object System.Diagnostics.Process
    $p.StartInfo = $psi
    [void]$p.Start()
    $out = $p.StandardOutput.ReadToEnd()
    $err = $p.StandardError.ReadToEnd()
    $p.WaitForExit()
    return [pscustomobject]@{ ExitCode = $p.ExitCode; Out = $out; Err = $err }
}

# ---------- 配色与小工具 ----------
$bg = [System.Drawing.Color]::FromArgb(24, 28, 38)
$panelBg = [System.Drawing.Color]::FromArgb(31, 37, 50)
$fg = [System.Drawing.Color]::FromArgb(235, 240, 248)
$muted = [System.Drawing.Color]::FromArgb(150, 164, 185)
$accent = [System.Drawing.Color]::FromArgb(44, 160, 255)
$danger = [System.Drawing.Color]::FromArgb(225, 92, 92)
$font = New-Object System.Drawing.Font('Microsoft YaHei UI', 9.5)
$fontTitle = New-Object System.Drawing.Font('Microsoft YaHei UI', 15, [System.Drawing.FontStyle]::Bold)
$fontMono = New-Object System.Drawing.Font('Consolas', 9)

function New-Label([string]$text, [int]$x, [int]$y, [int]$w = 150, [int]$h = 26) {
    $l = New-Object System.Windows.Forms.Label
    $l.Text = $text; $l.Location = New-Object System.Drawing.Point($x, $y); $l.Size = New-Object System.Drawing.Size($w, $h)
    $l.ForeColor = $fg; $l.BackColor = [System.Drawing.Color]::Transparent; $l.Font = $font
    return $l
}
function New-Button([string]$text, [int]$x, [int]$y, [int]$w = 128, [int]$h = 34, [bool]$primary = $true) {
    $b = New-Object System.Windows.Forms.Button
    $b.Text = $text; $b.Location = New-Object System.Drawing.Point($x, $y); $b.Size = New-Object System.Drawing.Size($w, $h)
    $b.FlatStyle = 'Flat'; $b.FlatAppearance.BorderSize = 0
    $b.BackColor = if ($primary) { $accent } else { [System.Drawing.Color]::FromArgb(62, 72, 92) }
    $b.ForeColor = [System.Drawing.Color]::White; $b.Font = $font; $b.Cursor = [System.Windows.Forms.Cursors]::Hand
    return $b
}
function New-TextBox([string]$text, [int]$x, [int]$y, [int]$w = 180) {
    $t = New-Object System.Windows.Forms.TextBox
    $t.Text = $text; $t.Location = New-Object System.Drawing.Point($x, $y); $t.Size = New-Object System.Drawing.Size($w, 28)
    $t.BackColor = $panelBg; $t.ForeColor = $fg; $t.BorderStyle = 'FixedSingle'; $t.Font = $font
    return $t
}
function New-Combo([int]$x, [int]$y, [int]$w = 260) {
    $c = New-Object System.Windows.Forms.ComboBox
    $c.Location = New-Object System.Drawing.Point($x, $y); $c.Size = New-Object System.Drawing.Size($w, 30)
    $c.DropDownStyle = 'DropDownList'; $c.Font = $font; $c.BackColor = $panelBg; $c.ForeColor = $fg
    return $c
}
function New-Track([int]$x, [int]$y, [int]$w, [int]$min, [int]$max, [int]$value) {
    $t = New-Object System.Windows.Forms.TrackBar
    $t.Location = New-Object System.Drawing.Point($x, $y); $t.Size = New-Object System.Drawing.Size($w, 42)
    $t.Minimum = $min; $t.Maximum = $max; $t.Value = $value; $t.TickFrequency = 1; $t.AutoSize = $false
    $t.BackColor = $panelBg
    return $t
}
function New-TabPage([string]$title) {
    $p = New-Object System.Windows.Forms.TabPage
    $p.Text = $title; $p.BackColor = $panelBg; $p.ForeColor = $fg; $p.Padding = New-Object System.Windows.Forms.Padding(14)
    return $p
}

# ---------- 窗口 ----------
$form = New-Object System.Windows.Forms.Form
$form.Text = 'ESC66 键盘控制台 · HFD801KJC'
$form.Size = New-Object System.Drawing.Size(940, 760)
$form.StartPosition = 'CenterScreen'; $form.BackColor = $bg; $form.ForeColor = $fg; $form.Font = $font
$form.MinimumSize = New-Object System.Drawing.Size(900, 700)

$title = New-Label 'ESC66 键盘控制台' 24 16 400 36
$title.Font = $fontTitle
$form.Controls.Add($title)
$subtitle = New-Label 'X-Battery · 有线 HFD801KJC · 05AC:024F MI_00 · 65 字节 Feature' 26 54 620 22
$subtitle.ForeColor = $muted; $subtitle.Font = (New-Object System.Drawing.Font('Microsoft YaHei UI', 8.5))
$form.Controls.Add($subtitle)
$lblConn = New-Label '正在检测…' 650 24 250 26
$lblConn.TextAlign = 'MiddleRight'; $lblConn.ForeColor = [System.Drawing.Color]::FromArgb(100, 220, 160)
$form.Controls.Add($lblConn)

$tabs = New-Object System.Windows.Forms.TabControl
$tabs.Location = New-Object System.Drawing.Point(22, 84); $tabs.Size = New-Object System.Drawing.Size(884, 520)
$tabs.Font = $font
$form.Controls.Add($tabs)

# ---------- 灯光 ----------
$tabLight = New-TabPage '  灯光与灯效  '
$tabs.TabPages.Add($tabLight)
$tabLight.Controls.Add((New-Label '灯效模式（19 种效果 + 关闭背光）' 18 18 380))
$cboMode = New-Combo 18 48 420; $tabLight.Controls.Add($cboMode)
$script:ModeNames = @('关闭背光','静态恒亮','单点亮','单熄灭','繁星点点','漫天飞雪','百花争艳','动态呼吸','光谱循环','彩泉涌动','多彩纵横','随波逐流','峰回路转','一触即发','一石二鸟','涟漪扩散','川流不息','重峦叠嶂','斜风细雨','来回穿梭')
$script:ModeAliases = @('off','static','single_on','single_off','starry','falling_snow','bloom','breathing','spectrum','spring','multi_axis','wave','rotating','trigger','two_birds','ripple','flowing','cascade','drizzle','shuttle')
for ($i = 0; $i -lt 20; $i++) { [void]$cboMode.Items.Add(('{0:00}  {1}  ({2})' -f $i, $script:ModeNames[$i], $script:ModeAliases[$i])) }
$tabLight.Controls.Add((New-Label '亮度' 18 100 80)); $trkBright = New-Track 100 92 330 0 15 15; $tabLight.Controls.Add($trkBright)
$lblBright = New-Label '15' 440 100 50; $tabLight.Controls.Add($lblBright)
$tabLight.Controls.Add((New-Label '动画速度' 18 148 80)); $trkSpeed = New-Track 100 140 330 0 10 10; $tabLight.Controls.Add($trkSpeed)
$lblSpeed = New-Label '10' 440 148 50; $tabLight.Controls.Add($lblSpeed)
$tabLight.Controls.Add((New-Label '方向' 18 198 80)); $cboDir = New-Combo 100 192 150; [void]$cboDir.Items.Add('0  正向'); [void]$cboDir.Items.Add('1  反向'); $tabLight.Controls.Add($cboDir)
$tabLight.Controls.Add((New-Label '颜色 RRGGBB' 18 246 100)); $txtColor = New-TextBox '00A0FF' 130 242 130; $tabLight.Controls.Add($txtColor)
$chkRandom = New-Object System.Windows.Forms.CheckBox; $chkRandom.Text = '随机颜色（厂商 UI 的开关；仅部分灯效支持）'; $chkRandom.Location = New-Object System.Drawing.Point(280, 246); $chkRandom.Size = New-Object System.Drawing.Size(380, 26); $chkRandom.ForeColor = $fg; $chkRandom.BackColor = [System.Drawing.Color]::Transparent; $tabLight.Controls.Add($chkRandom)
$btnLight = New-Button '应用到键盘' 18 300 160 40; $tabLight.Controls.Add($btnLight)
$btnLightOff = New-Button '关闭背光' 190 300 130 40 $false; $tabLight.Controls.Add($btnLightOff)
$tabLight.Controls.Add((New-Label '提示：切换模式/亮度/颜色后点“应用到键盘”。灯效值由 ESC66 厂商有线协议直接写入；本地档案会记住上次设置。' 18 360 820 42))
$tabLight.Controls[$tabLight.Controls.Count - 1].ForeColor = $muted
$tabLight.Controls[$tabLight.Controls.Count - 1].Font = (New-Object System.Drawing.Font('Microsoft YaHei UI', 8.5))

# ---------- 逐键 RGB ----------
$tabRgb = New-TabPage '  逐键 RGB  '
$tabs.TabPages.Add($tabRgb)
$tabRgb.Controls.Add((New-Label '物理键（66 个）' 18 18 200)); $cboRgbKey = New-Combo 18 48 300; $tabRgb.Controls.Add($cboRgbKey)
$tabRgb.Controls.Add((New-Label '颜色 RRGGBB' 340 18 120)); $txtRgb = New-TextBox 'FF0000' 340 48 130; $tabRgb.Controls.Add($txtRgb)
$btnRgbOne = New-Button '设置此键' 18 100 150 36; $tabRgb.Controls.Add($btnRgbOne)
$btnRgbAll = New-Button '全部设为该颜色' 180 100 170 36; $tabRgb.Controls.Add($btnRgbAll)
$btnRgbRead = New-Button '读取当前灯色表' 18 150 170 36 $false; $tabRgb.Controls.Add($btnRgbRead)
$lblRgbCurrent = New-Label '当前键灯色：—' 210 156 380; $tabRgb.Controls.Add($lblRgbCurrent)
$lstRgb = New-Object System.Windows.Forms.ListBox
$lstRgb.Location = New-Object System.Drawing.Point(18, 204); $lstRgb.Size = New-Object System.Drawing.Size(820, 250)
$lstRgb.BackColor = $bg; $lstRgb.ForeColor = $fg; $lstRgb.Font = $fontMono; $lstRgb.BorderStyle = 'FixedSingle'
$tabRgb.Controls.Add($lstRgb)
$lblRgbHint = New-Label '灯色表可读回（04 f5）；如果当前灯效不是“自定义灯光”，键盘可能返回全 0，这是固件行为。写入时会保留未选键的当前值。' 18 462 820 38
$lblRgbHint.ForeColor = $muted; $lblRgbHint.Font = (New-Object System.Drawing.Font('Microsoft YaHei UI', 8.5)); $tabRgb.Controls.Add($lblRgbHint)

# ---------- 改键 ----------
$tabMap = New-TabPage '  改键 / Fn 层  '
$tabs.TabPages.Add($tabMap)
$tabMap.Controls.Add((New-Label '层' 18 18 70)); $cboLayer = New-Combo 18 48 140; [void]$cboLayer.Items.Add('top'); [void]$cboLayer.Items.Add('fn'); $cboLayer.SelectedIndex = 0; $tabMap.Controls.Add($cboLayer)
$tabMap.Controls.Add((New-Label '物理键' 180 18 70)); $cboMapKey = New-Combo 180 48 280; $tabMap.Controls.Add($cboMapKey)
$tabMap.Controls.Add((New-Label '目标' 480 18 70)); $cboTarget = New-Combo 480 48 230; $tabMap.Controls.Add($cboTarget)
$targets = @('default','A','B','C','D','E','F','G','H','I','J','K','L','M','N','O','P','Q','R','S','T','U','V','W','X','Y','Z','0','1','2','3','4','5','6','7','8','9','F1','F2','F3','F4','F5','F6','F7','F8','F9','F10','F11','F12','esc','tab','caps','enter','space','backspace','insert','home','page_up','del','end','page_down','left','right','up','down','comma','period','slash','semicolon','quote','left_ctrl','right_ctrl','left_shift','right_shift','left_alt','right_alt','left_win','play_pause','stop','prev','next','vol_up','vol_down','mute')
foreach ($t in $targets) { [void]$cboTarget.Items.Add($t) }; $cboTarget.SelectedItem = 'A'
$tabMap.Controls.Add((New-Label '修饰键（可空，逗号分隔）' 18 100 220)); $txtMods = New-TextBox '' 250 96 190; $txtMods.Height = 28; $tabMap.Controls.Add($txtMods)
$btnMapApply = New-Button '应用改键' 18 150 150 38; $tabMap.Controls.Add($btnMapApply)
$btnMapClear = New-Button '清除此键' 180 150 130 38 $false; $tabMap.Controls.Add($btnMapClear)
$btnMapResetTop = New-Button '重置 Top 层' 330 150 130 38 $false; $tabMap.Controls.Add($btnMapResetTop)
$btnMapResetFn = New-Button '重置 Fn 层' 470 150 120 38 $false; $tabMap.Controls.Add($btnMapResetFn)
$btnMapResetAll = New-Button '重置全部改键' 600 150 150 38 $false; $tabMap.Controls.Add($btnMapResetAll)
$lblMapHint = New-Label "改键使用 HFD801KJC 的 576 字节整层表（Top=04 11，Fn=04 27）。每次应用都会重写整层，未设置的槽位为默认行为。`r`n支持：普通键、Ctrl/Shift/Alt/Win 修饰、多媒体键；也可在命令行用 --raw 写 4 字节动作（类型 0x02/03/06/07）。`r`n注意：固件不提供键位表读回；本工具把已写入的整层保存在本地档案中，跨电脑使用请导出/导入。"
$lblMapHint.Location = New-Object System.Drawing.Point(18, 220); $lblMapHint.Size = New-Object System.Drawing.Size(820, 110); $lblMapHint.ForeColor = $muted; $lblMapHint.Font = (New-Object System.Drawing.Font('Microsoft YaHei UI', 8.5)); $tabMap.Controls.Add($lblMapHint)

# ---------- 档案与诊断 ----------
$tabProf = New-TabPage '  档案 / 诊断  '
$tabs.TabPages.Add($tabProf)
$tabProf.Controls.Add((New-Label '预设文件（JSON）' 18 18 180)); $txtProfile = New-TextBox '' 18 48 560; $tabProf.Controls.Add($txtProfile)
$btnSave = New-Button '导出档案' 18 100 140 36; $tabProf.Controls.Add($btnSave)
$btnLoad = New-Button '导入并应用' 172 100 150 36; $tabProf.Controls.Add($btnLoad)
$btnRefresh = New-Button '刷新状态' 18 150 140 36 $false; $tabProf.Controls.Add($btnRefresh)
$btnProfilePath = New-Button '显示本地档案路径' 172 150 170 36 $false; $tabProf.Controls.Add($btnProfilePath)
$btnRevertSafe = New-Button '恢复安全默认灯光（静态蓝）' 360 150 250 36 $false; $tabProf.Controls.Add($btnRevertSafe)
$tabProf.Controls.Add((New-Label '状态输出' 18 206 120)); $txtLog = New-Object System.Windows.Forms.TextBox
$txtLog.Location = New-Object System.Drawing.Point(18, 234); $txtLog.Size = New-Object System.Drawing.Size(820, 220); $txtLog.Multiline = $true; $txtLog.ReadOnly = $true; $txtLog.ScrollBars = 'Vertical'; $txtLog.BackColor = $bg; $txtLog.ForeColor = $fg; $txtLog.Font = $fontMono; $txtLog.BorderStyle = 'FixedSingle'
$tabProf.Controls.Add($txtLog)

# 底部日志
$txtBottom = New-Object System.Windows.Forms.TextBox
$txtBottom.Location = New-Object System.Drawing.Point(24, 620); $txtBottom.Size = New-Object System.Drawing.Size(880, 76); $txtBottom.Multiline = $true; $txtBottom.ReadOnly = $true; $txtBottom.ScrollBars = 'Vertical'; $txtBottom.BackColor = $bg; $txtBottom.ForeColor = $muted; $txtBottom.Font = $fontMono; $txtBottom.BorderStyle = 'FixedSingle'
$form.Controls.Add($txtBottom)

# ---------- 状态与事件 ----------
$script:Keys = @()
$script:Colors = @{}
function Log([string]$msg) { $txtBottom.AppendText("[$(Get-Date -Format 'HH:mm:ss')] $msg`r`n"); $txtLog.AppendText("[$(Get-Date -Format 'HH:mm:ss')] $msg`r`n") }
function Show-Result($res, [string]$okMessage) {
    $text = ($res.Out + "`n" + $res.Err).Trim()
    if ($res.ExitCode -eq 0) { Log ($okMessage + $(if ($text) { " — " + ($text -replace "`r?`n", ' | ') } else { '' })) }
    else { Log ("失败：" + ($text -replace "`r?`n", ' | ')); [System.Windows.Forms.MessageBox]::Show($text, 'ESC66', 'OK', 'Warning') | Out-Null }
    return $res.ExitCode -eq 0
}
function Refresh-Status {
    $res = Invoke-Esc66 @('status', '--json')
    if ($res.ExitCode -ne 0) {
        $lblConn.Text = '未连接 / 无法读取'; $lblConn.ForeColor = $danger
        Log ("状态读取失败：" + $res.Err.Trim()); return
    }
    $st = $res.Out | ConvertFrom-Json
    $lblConn.Text = '● 已连接  ESC66 / HFD801KJC'; $lblConn.ForeColor = [System.Drawing.Color]::FromArgb(100, 220, 160)
    $script:Colors = @{}
    if ($st.colors) { foreach ($p in $st.colors.PSObject.Properties) { $script:Colors[[int]$p.Name] = [string]$p.Value } }
    $l = $st.profile.lighting
    if ($null -ne $l) {
        if ($l.mode -ge 0 -and $l.mode -lt 20) { $cboMode.SelectedIndex = [int]$l.mode }
        $trkBright.Value = [Math]::Min(15, [Math]::Max(0, [int]$l.brightness)); $trkSpeed.Value = [Math]::Min(10, [Math]::Max(0, [int]$l.speed))
        $cboDir.SelectedIndex = [Math]::Min(1, [Math]::Max(0, [int]$l.direction)); $chkRandom.Checked = [bool]$l.colorful
        if ($l.color) { $txtColor.Text = ('{0:X2}{1:X2}{2:X2}' -f [int]$l.color[0], [int]$l.color[1], [int]$l.color[2]) }
    }
    Update-RgbList
    Log ("状态：" + $(if ($st.led_table_readable) { '灯色表可读' } else { '灯色表暂不可读' }) + "，本地改键 Top=$($st.profile.remap_top.PSObject.Properties.Count) Fn=$($st.profile.remap_fn.PSObject.Properties.Count)")
}
function Update-RgbList {
    $lstRgb.Items.Clear()
    if (-not $cboRgbKey.SelectedItem) { return }
    $parts = ([string]$cboRgbKey.SelectedItem).Split('|'); $idx = [int]$parts[0]; $light = [int]$parts[1]
    $selectedHex = if ($script:Colors.ContainsKey($light)) { $script:Colors[$light] } else { '000000' }
    $lblRgbCurrent.Text = "当前键灯色：#$selectedHex"
    foreach ($k in $script:Keys) {
        $hex = if ($script:Colors.ContainsKey([int]$k.light)) { $script:Colors[[int]$k.light] } else { '—' }
        [void]$lstRgb.Items.Add(('{0,3}  {1,-14} light={2,-3}  #{3}' -f $k.index, $k.id, $k.light, $hex))
    }
}
function Load-Keys {
    $res = Invoke-Esc66 @('keys', '--json')
    if ($res.ExitCode -ne 0) { Log ("读取键表失败：" + $res.Err.Trim()); return }
    $script:Keys = @($res.Out | ConvertFrom-Json)
    $cboRgbKey.Items.Clear(); $cboMapKey.Items.Clear()
    foreach ($k in $script:Keys) {
        $item = "{0}|{1}|{2}" -f $k.index, $k.light, $k.label
        [void]$cboRgbKey.Items.Add($item); [void]$cboMapKey.Items.Add($item)
    }
    if ($cboRgbKey.Items.Count -gt 0) { $cboRgbKey.SelectedIndex = 0 }
    if ($cboMapKey.Items.Count -gt 0) { $cboMapKey.SelectedIndex = 0 }
}

$trkBright.Add_ValueChanged({ $lblBright.Text = [string]$trkBright.Value })
$trkSpeed.Add_ValueChanged({ $lblSpeed.Text = [string]$trkSpeed.Value })
$cboRgbKey.Add_SelectedIndexChanged({ Update-RgbList })
$btnLight.Add_Click({
    $m = $cboMode.SelectedIndex; if ($m -lt 0) { $m = 1 }
    $cliArgs = @('lighting','--mode',[string]$m,'--brightness',[string]$trkBright.Value,'--speed',[string]$trkSpeed.Value,'--direction',[string]$cboDir.SelectedIndex,'--color',$txtColor.Text.Trim(),'--colorful',$(if ($chkRandom.Checked) {'on'} else {'off'}))
    $res = Invoke-Esc66 $cliArgs; if (Show-Result $res '灯光已应用') { }
})
$btnLightOff.Add_Click({ $res = Invoke-Esc66 @('lighting','--mode','off'); if (Show-Result $res '已关闭背光') { $cboMode.SelectedIndex = 0 } })
$btnRgbOne.Add_Click({
    if (-not $cboRgbKey.SelectedItem) { return }
    $id = ([string]$cboRgbKey.SelectedItem).Split('|')[2]
    $res = Invoke-Esc66 @('colors','--set',"$id=$($txtRgb.Text.Trim())"); if (Show-Result $res "已写入 $id 的颜色") { Refresh-Status }
})
$btnRgbAll.Add_Click({ $res = Invoke-Esc66 @('colors','--all',$txtRgb.Text.Trim()); if (Show-Result $res '已写入全部物理键颜色') { Refresh-Status } })
$btnRgbRead.Add_Click({ Refresh-Status })
$btnMapApply.Add_Click({
    if (-not $cboMapKey.SelectedItem -or -not $cboTarget.SelectedItem) { return }
    $id = ([string]$cboMapKey.SelectedItem).Split('|')[2]
    $a = @('remap','--layer',[string]$cboLayer.SelectedItem,'--key',$id,'--to',[string]$cboTarget.SelectedItem)
    if ($txtMods.Text.Trim()) { $a += @('--mods',$txtMods.Text.Trim()) }
    $res = Invoke-Esc66 $a; if (Show-Result $res "改键已提交：$id → $($cboTarget.SelectedItem)") { }
})
$btnMapClear.Add_Click({
    if (-not $cboMapKey.SelectedItem) { return }
    $id = ([string]$cboMapKey.SelectedItem).Split('|')[2]
    $res = Invoke-Esc66 @('remap','--layer',[string]$cboLayer.SelectedItem,'--key',$id,'--to','default'); if (Show-Result $res "已清除 $id 的改键") { }
})
$btnMapResetTop.Add_Click({ $res = Invoke-Esc66 @('remap-reset','--layer','top'); if (Show-Result $res 'Top 层改键已重置') { } })
$btnMapResetFn.Add_Click({ $res = Invoke-Esc66 @('remap-reset','--layer','fn'); if (Show-Result $res 'Fn 层改键已重置') { } })
$btnMapResetAll.Add_Click({ if ([System.Windows.Forms.MessageBox]::Show('将清空 Top 与 Fn 两层全部改键（设备与本地档案）。继续？','重置全部改键','YesNo','Question') -eq 'Yes') { $res = Invoke-Esc66 @('remap-reset','--layer','all'); if (Show-Result $res '全部改键已重置') { } } })
$btnSave.Add_Click({
    $path = $txtProfile.Text.Trim(); if (-not $path) { $path = Join-Path $root 'esc66-profile.json'; $txtProfile.Text = $path }
    $res = Invoke-Esc66 @('profile','save',$path); if (Show-Result $res "档案已导出到 $path") { }
})
$btnLoad.Add_Click({
    $path = $txtProfile.Text.Trim(); if (-not $path) { [System.Windows.Forms.MessageBox]::Show('请填写预设 JSON 路径。','ESC66') | Out-Null; return }
    $res = Invoke-Esc66 @('profile','apply',$path); if (Show-Result $res "已应用档案 $path") { Refresh-Status }
})
$btnRefresh.Add_Click({ Refresh-Status })
$btnProfilePath.Add_Click({ $res = Invoke-Esc66 @('profile','path'); Show-Result $res '本地档案路径' | Out-Null })
$btnRevertSafe.Add_Click({ $res = Invoke-Esc66 @('lighting','--mode','static','--brightness','10','--speed','8','--color','0080FF','--colorful','off'); if (Show-Result $res '已恢复安全默认灯光（静态蓝）') { Refresh-Status } })

$form.Add_Shown({
    try { Load-Keys; Refresh-Status } catch { Log ("初始化异常：" + $_.Exception.Message) }
})
[void]$form.ShowDialog()

