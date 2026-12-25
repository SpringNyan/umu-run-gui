# umu-run-gui

`umu-run-gui` 是 [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher) 的图形启动器,用 Rust + [GPUI](https://gpui.rs)/[gpui-kit](https://github.com/longbridge/gpui-kit) 编写,面向小屏和触控设备。

**界面语言为英文。** 发布物只有一个可执行文件 `umu-run-gui`;官方 `umu-run` zipapp 已内嵌在二进制中。运行时只需要系统 `python3`(umu 1.4.4 要求 ≥ 3.10)以及 GPUI 所需的基础图形库。umu 自身在运行时仍会把 Steam Runtime / Proton 下载到 `~/.local/share/umu`,并创建 Wine prefix,这些属于运行数据而不是发布文件。

## 项目结构

```
.
├── Cargo.toml / Cargo.lock
├── LICENSE                     本项目 GPL-3.0-or-later 许可证
├── README.md
├── src/
│   ├── main.rs                 入口:主题、窗口(默认最大化)、打开窗口
│   ├── app.rs                  应用状态:目录导航、列表事件、启动流程、根布局
│   ├── browser.rs              文件系统模型:读取/过滤/排序目录、虚拟列表 delegate、文件行渲染
│   ├── launcher.rs             内嵌 umu-run 的释放、外部 runner 回退、启动命令构建
│   ├── options.rs              快速参数模型、参数分词、环境变量组装及单元测试
│   ├── scale.rs                界面缩放:默认跟随系统 DPI,可选 UMU_RUN_GUI_ABSOLUTE_SCALE 绝对倍率
│   └── ui/
│       ├── mod.rs              外壳:标题栏、状态栏、横竖屏布局判定
│       ├── browser_view.rs     浏览器视图:工具栏、Only .exe/.bat/.cmd / Show hidden、文件列表
│       ├── control_panel.rs    启动控制:选中文件卡片、Run 按钮、快速参数 checkbox、高级选项
│       ├── log_dialog.rs       运行日志浮层:实时输出、自动滚动、退出按钮
│       ├── sheet.rs            竖屏底部可展开/收起的 launch sheet
│       └── widgets.rs          可复用小组件(统一尺寸图标按钮、带标签输入框)
└── vendor/
    ├── umu-run-1.4.4           官方 umu-launcher 1.4.4 zipapp(内嵌到二进制)
    ├── LICENSE.umu-launcher    上游 GPLv3 许可证
    └── README.md               来源、版本、校验值与释放位置说明
```

界面全部使用 GPUI 的 flex 正常流布局(嵌套 `h_flex` / `v_flex`,主区域 `flex_1` + `min_h_0`),**没有绝对定位**;滚动区域使用 gpui-kit 的滚动条,列表使用 gpui-kit 的虚拟列表。

## 交互

- 文件浏览器从 `~` 开始,文件夹优先、忽略大小写按名称排序。
- **单击**文件夹 → 进入该文件夹;**单击**任意非文件夹文件 → 选中该文件(竖屏下会自动展开底部 sheet),点击 Run 交给 `umu-run` 启动;`.exe`、`.bat`、`.cmd` 会显示播放图标和类型徽标。
- 顶栏按钮:`↑` 上级目录、`⌂` 主目录、`↻` 刷新;路径把 home 显示为 `~`。
- `Only .exe/.bat/.cmd` 只保留文件夹和 `.exe`/`.bat`/`.cmd`(默认勾选);取消勾选后可以选择任意非文件夹文件交给 `umu-run` 尝试运行(例如 `.msi` 等);`Show hidden files` 显示点开头的文件。
- 选中任意非文件夹文件后点击 **Run** 经内嵌的 `umu-run` 启动:
  - 启动期间 **Run 变灰并显示 `Running...`**,不能再次启动。
  - 同窗口内弹出模态日志浮层(gpui-component `Dialog`,不是新窗口),实时显示 `umu-run` 的 stdout/stderr,自动滚到底部;浮层不能用 Esc 或点击遮罩关闭,运行结束后需点击标题右侧的 `Close`。
  - 日志浮层横竖屏都撑满窗口,四周保留相同的 16px 边距,日志区域占用标题与提示外的全部高度和宽度。日志文本可拖动选中,Ctrl/Cmd+C 复制所选内容(可跨多行);新日志到来时自动滚到底部。
  - 直接子进程仍然是 `umu-run` 本身,它用 `Popen(...).wait()` 等待游戏退出;游戏/umu-run 退出后浮层**不会自动关闭**,状态栏显示 `<name> (PID …) exited: <status>`,标题右侧按钮从红色 `Quit` 变为普通 `Close`,点击 `Close` 才关闭浮层并恢复 Run。
  - 运行时日志浮层标题右侧是红色 `Quit` 按钮:它终止本次启动的应用(umu-run 及其启动的游戏/Proton 进程树,Linux 上通过 `/proc` 收集后代后先 SIGTERM、超时再 SIGKILL);进程结束后按钮变为普通 `Close`,点击后才关闭浮层,GUI 本身保持打开。
- 快速选项(位于 Run 下方,以 checkbox 呈现):
  - `--use-angle=gl` / `--use-angle=vulkan`:互斥,作为游戏参数追加在 `.exe` 之后
  - `PROTON_USE_WINED3D=1`:设置同名环境变量,不作为游戏参数传递
  - `WINEDLLOVERRIDES="winhttp=n,b"`:设置 `WINEDLLOVERRIDES=winhttp=n,b` 环境变量
- 所有可滚动区域的纵向滚动条**始终显示**(主题设为 `ScrollbarMode::Always`)且加宽为便于触摸拖动的尺寸,包括文件列表、右侧参数面板、竖屏 sheet 和日志浮层;默认跟随系统 DPI,设置绝对缩放时按绝对倍率放大。
- `Advanced options` 折叠区:`Allow Proton & runtime updates` checkbox、附加参数(支持引号分词)、额外环境变量、`GAMEID`、`WINEPREFIX`、`PROTONPATH`;路径里的 `~` 会展开为 home。
- 额外环境变量按 `KEY=VALUE` 空格分隔(支持引号包裹含空格的值,如 `PROTON_LOG=1 FOO="a b"`),传给 `umu-run`;同名变量排在 `GAMEID`/`WINEPREFIX`/`PROTONPATH`/不更新模式默认值之后,会覆盖这些值。
- `Advanced options` 里的 `Allow Proton & runtime updates` checkbox 控制是否允许 `umu-run` 检查/下载 Proton 与 Steam Runtime 更新(默认不勾选):
  - 未勾选时传入 `UMU_HTTP_TIMEOUT=0.001` 和 `UMU_HTTP_RETRIES=0`,跳过 UMU/GE-Proton 与 Steam Runtime 的更新检查,直接使用已安装的 Proton/运行时。
  - 勾选后不注入这两个变量,`umu-run` 使用默认的 5 秒超时 × 3 次重试检查并下载 UMU/GE-Proton 新版本与增量补丁、Steam Runtime 新版本。
- 键盘同样可用:方向键高亮文件,Enter 确认(进入文件夹 / 选中文件)。

最终命令形如:

```sh
[GAMEID=xxx WINEPREFIX=~/Games/umu/xxx PROTONPATH=GE-Proton \
  UMU_HTTP_TIMEOUT=0.001 UMU_HTTP_RETRIES=0] \
  python3 ~/.local/share/umu-run-gui/runtime/umu-run-1.4.4 \
  /path/to/game.exe --use-angle=gl -windowed
```

`umu-run` 的进程工作目录会设为游戏所在文件夹。

## 窗口与布局

- 默认启动为**最大化**。设置 `UMU_RUN_GUI_SIZE=960x540` 时以指定固定窗口尺寸启动,便于测试或固定窗口场景:

```sh
UMU_RUN_GUI_SIZE=960x540 ./umu-run-gui
```

- 横屏(宽 > 高 且 宽 ≥ 560px):左侧文件浏览器 + 右侧固定宽控制面板,面板可独立滚动。
- 竖屏(其他情况,含竖屏和过窄窗口):文件浏览器在上 + 底部可收起 sheet。
- 竖屏 sheet 收起时是常驻的扁长条,显示当前选中文件/路径和展开箭头;点击整条即可展开或收起。展开时占内容区约 48% 高度,内部可滚动;选中文件会自动展开;进入文件夹时自动收起。
- 右侧面板宽 400px(较窄窗口缩到 280px 并改用单列 checkbox);竖屏 ≥480px 宽时快速参数为两列,更窄时单列。

以上布局阈值和尺寸均为 1x 设计像素,默认跟随系统 DPI;也可按下面的绝对缩放一起放大。

### 界面缩放

默认**不使用绝对缩放**,界面完全跟随系统 DPI/平台缩放因子(和普通应用一样)。

如果系统全局 DPI 必须保持 100%(例如游戏也使用系统 DPI),可以单独让本应用按固定
绝对倍率显示:

```sh
UMU_RUN_GUI_ABSOLUTE_SCALE=3 ./umu-run-gui
# 或
UMU_RUN_GUI_ABSOLUTE_SCALE=300% ./umu-run-gui
```

- 设置后是**绝对**倍率,与平台缩放因子无关:应用内部按 `target / 平台缩放因子` 换算
  rem,因此最终物理显示始终等于设定倍率(平台 200% 时设 3 仍然显示为 3 倍,不会变成 6 倍)。
- 未设置(或无效值)时跟随平台缩放;支持 `3`、`3.0`、`300%`,范围限制在 `0.5`–`4.0`。
- 运行时在每次渲染检查 `window.scale_factor()`,平台缩放变化时自动重算,不需要重启应用。
  目前在 X11 后端下 GPUI 只在连接时读取一次缩放因子,Wayland 下会随输出缩放变化更新。
- 只影响本 GUI 的布局单位、字体、图标和控件尺寸,不会设置任何 DPI 环境变量,也不会传给
  `umu-run` 启动的游戏进程。日志浮层的边距和尺寸同样按倍率缩放;滚动条宽度也按同样规则
  处理(默认跟随系统 DPI,设置绝对缩放时按绝对倍率)。
- 布局断点使用"物理尺寸 ÷ 目标倍率"后的设计像素判定,所以 3 倍下窗口会按可用设计空间
  自动切换横竖屏,而不是把 1 倍布局硬放大。

## 内嵌 umu-run

构建时把官方 `umu-run` zipapp 静态嵌入二进制:

```rust
const EMBEDDED_UMU_RUN: &[u8] = include_bytes!("../vendor/umu-run-1.4.4");
```

该 zipapp 来自官方 release 1.4.4 的 `umu-launcher-1.4.4-zipapp.tar`,已经内置 `umu/`、`python-xlib`、`urllib3`、`truststore`、`six`。首次启动时释放到:

```text
$XDG_DATA_HOME/umu-run-gui/runtime/umu-run-1.4.4
# 未设置 XDG_DATA_HOME 时:
~/.local/share/umu-run-gui/runtime/umu-run-1.4.4
```

随后用 `python3 <释放路径> <exe> [参数...]` 启动。`PYTHON` 环境变量可替换解释器。

只有内嵌 payload 无法释放时才会回退到外部 runner:本程序同目录的 `umu-run` / `umu/umu-run` / `umu_run.py` 等、`PATH` 中的 `umu-run`、`~/.local/bin/umu-run`。正常情况下发布目录只需要一个文件:

```text
umu-run-gui
```

## 构建

```sh
cargo build --release
# 产物: target/release/umu-run-gui
```

Linux 构建依赖(Debian / Ubuntu,需要 root 或 sudo):

```sh
sudo apt update
sudo apt install -y \
  build-essential pkg-config \
  libfontconfig1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev

# 验证 fontconfig 的 pkg-config 文件已安装:
pkg-config --modversion fontconfig
pkg-config --cflags --libs fontconfig
```

如果构建时报 `Package fontconfig was not found` / `The system library fontconfig ... was not found`,
说明缺少 `libfontconfig1-dev`(或 `pkg-config`),安装上面两个包即可;不需要手动设置
`PKG_CONFIG_PATH`,`/usr/lib/x86_64-linux-gnu/pkgconfig/fontconfig.pc` 默认就在搜索路径中。

其他发行版:

```sh
# Fedora
sudo dnf install -y gcc pkgconf-pkg-config fontconfig-devel libxkbcommon-devel libxkbcommon-x11-devel
# Arch Linux
sudo pacman -S --needed base-devel pkgconf fontconfig libxkbcommon
```

运行需要 Vulkan/OpenGL 驱动(Ubuntu 示例):

```sh
sudo apt install -y mesa-vulkan-drivers
```

测试:

```sh
cargo test
```

单元测试覆盖参数分词、ANGLE 互斥、参数顺序、快速环境开关、额外环境变量覆盖、默认 HTTP 检查限制、命令构建顺序、内嵌 runner 的调用方式以及绝对缩放参数解析。

## 许可证

本项目沿用上游 umu-launcher 的许可证,同样以 **GPL-3.0-or-later** 发布,完整文本见 [`LICENSE`](LICENSE)。

内嵌的 umu-run 来自 umu-launcher,采用 GPL-3.0-or-later。相关许可证与来源见
[`vendor/README.md`](vendor/README.md) 和 [`vendor/LICENSE.umu-launcher`](vendor/LICENSE.umu-launcher)。
分发二进制时需遵守 GPLv3 的源码与许可证提供义务。
