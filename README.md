# Vita Theme Architect 中文启动器 (zh-CN)

## 下载

[VitaThemeArchitect-zhCN.exe（Releases）](https://github.com/Moyxi-Team/VitaThemeArchitect-zhCN/releases/latest)



**Based on VitaTheme Architect by Slyfalco — https://github.com/Slyfalco/Vita-Theme-Architect**

给 [VitaTheme Architect](https://github.com/Slyfalco/Vita-Theme-Architect) v4.0 用的外挂式中文化启动器。
**不修改官方任何文件**，官方 exe 与 `vtaonline.dll` 一个字节都不动，因此官方构建的完整性校验、
社区浏览器、主题提交、自动更新全部照常可用。

> VitaTheme Architect 的官方构建带完整性保护，非官方构建（自行编译）无法使用在线功能。
> 所以中文化没有采用"改源码重新编译"的路线，而是在启动时替换进程内存中的界面文本。
> 本仓库不包含、也不修改上游任何源码。

## 效果

![社区浏览器](docs/community-browser.png)

![主题库](docs/theme-library.png)

已覆盖 **414 处界面文案 / 159 条文本**，含：

- 侧边导航：主题库 / 主题制作 / 社区浏览器
- 社区浏览器：搜索、排序、筛选（全部 / 认证 / 高分 / 精选）、分页、主题详情字段、
  下载并导入、快速安装、自动部署到 PS Vita
- 主题库：搜索、筛选、导入 zip / 文件夹 / 多个主题 / 从 PS Vita 导入、
  发送到 PS Vita、FTP 状态、空状态提示
- 通用对话框：确认 / 取消 / 详情展开等

## 用法

1. 从 [Releases](../../releases) 下载 `VitaThemeArchitect-zhCN.exe`
2. 放到 Vita Theme Architect 的安装目录下（与 `app` 文件夹同级），例如
   `E:\ruanjian\VitaThemeArchitect\`
3. 双击运行即可。想长期使用就给它建个桌面快捷方式

也可以把官方 exe 的路径作为参数传进去：

```
VitaThemeArchitect-zhCN.exe "D:\Games\VitaThemeArchitect\app\vitaThemeArchitect.exe"
```

原来的官方快捷方式保持不动，随时可以从它启动纯英文原版，两套并存。

## 原理

1. 以 `CREATE_SUSPENDED` 挂起方式启动官方 `vitaThemeArchitect.exe`
2. 从 PEB 读取映像基址，按内置的 RVA 表定位界面文本
3. **写入前逐条校验原文字节**，完全一致才 `VirtualProtectEx` + `WriteProcessMemory` 写入等长中文
4. 恢复页保护属性，`ResumeThread` 放行

因为写入是**原地等长**覆盖（UTF-8 字节数不超过原文，不足补空格），既不改变任何字符串的地址，
也不改变任何长度常量，所以程序内部所有字符串比较、配置读写、路径拼接逻辑都保持原样。

如果版本不匹配（RVA 对不上），对应条目会被跳过而不是盲写，不会损坏进程。

## 为什么有些词还是英文

Slint 的界面字符串是 `(指针 + 长度)`，长度是编译进代码段的常量，改不了；字符串在 `.rdata` 里
又是紧密相连、没有空隙的。所以中文的 UTF-8 字节数必须 ≤ 原文字节数（1 个汉字 3 字节）。

以下词条经实测会破坏程序内部逻辑（程序启动即退出或卡死），因此保留英文：

| 保留 | 原因 |
| --- | --- |
| `Settings` | 同时被程序内部当作配置标识 |
| `Close` / `Cancel` / `Delete` / `Next` | 与内部命令标识耦合 |
| `Error` | 343 处引用，多用于错误分类而非界面文字 |
| `Lock` | 内部状态标识 |
| `Guide` | 仅 5 字节，装不下「指南」（最多 1 个汉字），留原文更整齐 |

## 自行构建

需要 Rust 工具链（MSVC）。

```bat
cd launcher
cargo build --release
```

产物在 `target/release/VitaThemeArchitect-ZH.exe`，可自行改名为 `VitaThemeArchitect-zhCN.exe`。

## 调试开关

在启动器同目录放一个 `vta_zh_debug.cfg` 可以缩小替换范围，用于排查：

```
minlen=8                                              只替换原文长度 >= 8 字节的条目
maxlen=14                                             只替换原文长度 <= 14 字节的条目
skip=Settings;Lock;Next;Error;Close;Delete;Cancel     排除指定原文（分号分隔，保留首尾空格）
```

无此文件时执行完整替换表。

## 适用范围

- 目标版本：Vita Theme Architect **v4.0**（官方发布版，Windows x64）
- 版本不一致时不会破坏程序，但大部分文案不会被替换（启动器会弹窗提示）

## 许可与署名

- 上游项目：Vita Theme Architect © Slyfalco — https://github.com/Slyfalco/Vita-Theme-Architect
- 本仓库仅包含独立编写的启动器源码与文本对照表，不含上游任何代码或资源
- 本工具为个人汉化用途，非官方发布，与上游作者无关；使用本工具产生的问题由使用者自行承担
- 若上游作者有异议，本仓库将立即停止分发
