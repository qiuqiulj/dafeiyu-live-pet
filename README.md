# 🐳 大肥鱼直播桌宠 · DaFeiYu Live Pet (`dafeiyu3.0`)

一款基于 **Tauri v2 (Rust) + Vue 3 + TypeScript** 打造的 Windows 本地透明交互直播桌宠，以呆萌的深海小鲸鱼「大肥鱼」为主体，集 **键鼠/手柄全局同步映射**、**Q 版双手握柄精细动画**、**渐进冒火打字特效**、**抖音直播伴侣免 OBS 绿幕接入** 以及 **DeepSeek AI 直播间弹幕读评 + 同步语音播报** 于一体。

> **🤔 为什么从 `1.0` 直接跳到 `3.0`？（关于神秘消失的 `2.0`）**
> 悄悄交代一下：原本的「大肥鱼 2.0」曾经雄心勃勃地尝试用脚本帮大肥鱼直接往抖音公屏里发回复弹幕，结果刚露头就触发了平台的反脚本/风控机制，光荣“进小黑屋”还没来得及跟大家见面就下线了 🐳💨。痛定思痛之后，我们彻底砍掉所有公屏写入脚本，重构为 **「纯只读静音监听 + 桌宠头顶大字聊天框 + 桌面音频同步语音播报」** 的零风控方案——手机和电脑观众都能看清听清，于是干脆跳过 2.0，直接端出全新形态的 **大肥鱼 3.0**！

---

## 🙏 致谢与参考项目

本项目的形象素材、互动理念与开源音色均基于并致谢以下优秀开源项目：

1. **大肥鱼主体形象、透明动画与素材生态**：[`PC2005-cloud/dsh-pet`](https://github.com/PC2005-cloud/dsh-pet)（MIT 协议）
   - 提供了大肥鱼全套 115 个透明通道 WebM 动画、27 张表情包、点击音效、字体与日常“生活流”动作设计。
2. **键鼠与手柄同步映射灵感**：[`ayangweb/BongoCat`](https://github.com/ayangweb/BongoCat)
   - 提供了跨应用全局输入监听与桌宠实时跟手拍打的交互参考。
3. **大肥鱼专属开源音色与本地声音服务**：[`Esmerubphire/astrbot_plugin_feiyu_voice`](https://github.com/Esmerubphire/astrbot_plugin_feiyu_voice)（CosyVoice3 微调声库，含 `cute` / `gentle` 双声线）
   - 底层大肥鱼中文少女语音素材致谢 Bilibili UP 主「尹紫鹭幻想社」开源数据集 [`YinZilu/da-fei-yu-girl-voice-zh`](https://modelscope.cn/datasets/YinZilu/da-fei-yu-girl-voice-zh)（CC BY-NC 4.0，仅限非商业个人娱乐用途）。

---

## 🖼️ 直播间实机效果预览（右下角大肥鱼 · 绿幕抠像零杂边）

| 默认日常「生活流」状态 | Q 版桌台同步状态 |
| :---: | :---: |
| ![默认日常状态](./docs/previews/01-idle-daily.jpg) | ![Q版桌台状态](./docs/previews/02-q-typing-desk.jpg) |
| **Q 版高频敲击 + 按键字母飞出** | **渐进冒火敲电脑暴走状态** |
| ![Q版打字连击](./docs/previews/03-q-typing-combo.jpg) | ![渐进冒火暴走](./docs/previews/04-fiery-overdrive.jpg) |

---

## ✨ `dafeiyu3.0` 新增与核心功能

### 1. 🎮 全新：原生全局手柄映射 & Q 版双手握柄精细动画
- **原生 Windows 手柄监听**：基于 Rust 原生 `XInput` + `WinMM` 双后端，自动兼容 **Xbox / PlayStation / Switch** 手柄（带摇杆死区防漂移），无需切窗口或额外驱动，全屏玩游戏也能实时跟手映射。
- **Q 版专属蓝白鲸鱼手柄姿态**：检测到手柄输入时，Q 版大肥鱼会自动收起键鼠桌台，切换为**双手握持蓝白鲸鱼手柄**的 4 帧正面无缝动画（待机 / 左手推摇杆十字键 / 右手按 ABXY / 双手激战开心眯眼笑），彻底杜绝鬼畜翻面；并附带摇杆柔顺倾斜阻尼、手柄按键彩色发光与顶部肩键火花。
- **底部实时手柄 HUD**：同步展示左右摇杆偏移、十字键、ABXY 与 `LB / RB / LT / RT` 按下高亮，可在控制台一键切换 Xbox / PS / Switch 键帽图标。

### 2. 💬 全新：直播间 AI 弹幕互动 + 气泡与语音 1:1 同步
- **内置抖音弹幕只读静音监听（告别 F12 贴脚本）**：在控制台填入直播间号即可一键拉起内置静音监听窗（首次扫码登录一次持久生效，打开绿幕采集窗自动随启），纯只读零风控、不向公屏发任何内容。
- **DeepSeek 新代模型接梗**：内置支持 **`DeepSeek-V4.1-Flash`（极速约 1.2s，推荐直播）** 与 **`DeepSeek-V4-Pro`（旗舰最强）**，活泼搞怪带点小傲娇人设，替专注打游戏的主播实时读弹幕、接梗聊天（API Key 仅保存在本机配置目录）。
- **气泡 ↔ 语音完全同生命周期（走桌面音频，无需麦克风）**：拿到 AI 回复后，头顶大字聊天框与语音播报**同时开始、语音一播完聊天框立刻收起**；音频仅从桌面端输出（直播伴侣采集桌面音频即可，零回声）。
- **5 套聊天框主题 + 字号自由调节**：控制台支持 `14px ~ 28px` 实时字号滑块与 **深海霓虹 / 经典白底蓝边 / 奶油软萌 / 漫画撞色 / 极简黑底字幕** 5 套实色防绿边样式，并附所见即所得实时预览。
- **多引擎语音支持**：开箱默认使用 **内置二次元少女调音**（零显存、零配置即开即用）；同时支持升级切换为 **本地 FeiyuVoice-CosyVoice3（大肥鱼官方微调声库）**、云端神经语音（CosyVoice2 / OpenAI TTS）或本地 GPT-SoVITS v2。

### 3. ⌨️ 键鼠双形态映射 & 直播间无缝接入（继承并持续打磨）
- **双形态全局键盘同步（默认 `Ctrl+Q` 一键切换）**：一体成型 Q 版桌台态（6 帧手势 + 36 键透视发光 + 两侧飞字不挡脸）与 4 阶段渐进冒火敲电脑态，阈值与快捷键均可在控制台自由修改。
- **日常「生活流」与像素级透明穿透**：115 个透明 WebM 动画 + 27 张表情包 + 音效；精准像素级点击穿透、脚底控制台悬停防瞬消、静默无黑框托盘常驻。
- **抖音直播伴侣免 OBS 绿幕窗 & OBS 透明源**：一键开启无绿边绿幕/品红/蓝幕/黑幕捕获窗；同步提供 `http://127.0.0.1:19800/obs` 透明浏览器源。
- **清爽精简 4 标签控制台**：收纳为 `🎹 外观与键鼠`、`📺 抖音直播`、`🤖 AI 弹幕语音`、`🎬 动画与表情包`。

---

## 📦 快速使用（推荐下载 Release 绿色包）

- **最新版本（推荐）**：前往 [**Releases · `dafeiyu3.0`**](https://github.com/qiuqiulj/dafeiyu-live-pet/releases/tag/dafeiyu3.0) 下载 `dafeiyu3.0-win-x64.zip`（含手柄映射、Q 版握柄动画与 AI 弹幕语音互动）。
- **经典轻量版**：如果你只需要纯键鼠映射 + 直播绿幕，也可前往 [**Releases · `dafeiyu1.0`**](https://github.com/qiuqiulj/dafeiyu-live-pet/releases/tag/dafeiyu1.0) 下载 `dafeiyu1.0-win-x64.zip`。

1. 下载并解压压缩包到任意文件夹。
2. 双击 **`启动大肥鱼桌宠.vbs`** 静默无黑框启动（也可使用 `启动大肥鱼桌宠.bat`）。
3. 悬停大肥鱼点击脚底 **`⚙ 控制台`** 或右下角系统托盘图标：
   - **外观与键鼠**：配置键盘/手柄映射、快捷键、冒火阈值与缩放；
   - **抖音直播**：开启绿幕捕获窗口（供抖音直播伴侣「窗口捕获 + 绿幕抠图」使用），填入你的抖音直播间号开启免 F12 弹幕监听；
   - **AI 弹幕语音**：填入你自己的 DeepSeek API Key，选择气泡主题与字号，开箱即可用内置二次元语音与弹幕互动！

> 运行环境要求：Windows 10 / 11（64 位），系统自带 Edge WebView2 即可运行，基础版（含内置语音）无需安装 Python / Node.js / Rust，也不占显卡显存。

---

## 🎙️ 进阶：本地部署大肥鱼专属开源音色（FeiyuVoice-CosyVoice3）

Release 打包版默认启用 **「内置二次元少女调音」**（免部署、0 显存）。如果你拥有 NVIDIA 独显（建议 ≥ 8GB 显存，如 RTX 4060）并希望用上高还原度的大肥鱼官方微调声线（支持 **`cute` 活泼可爱** / **`gentle` 温柔轻声** 双声线），可按以下 4 步接入 [`Esmerubphire/astrbot_plugin_feiyu_voice`](https://github.com/Esmerubphire/astrbot_plugin_feiyu_voice)：

1. **克隆语音仓库并准备独立 Python 3.11 + CUDA 环境**（推荐将 `feiyu-voice` 放在本桌宠目录的**同级目录**，也可通过环境变量 `FEIYU_VOICE_DIR` 指定路径）：
   ```powershell
   # 1. 克隆官方语音仓库（放在 fatfish-pet 同级目录）
   git clone --depth 1 https://github.com/Esmerubphire/astrbot_plugin_feiyu_voice.git feiyu-voice

   # 2. 拉取匹配的 CosyVoice 推理源码（固定 commit）
   git clone --no-checkout https://github.com/FunAudioLLM/CosyVoice.git feiyu-voice\runtime_tts\source
   git -C feiyu-voice\runtime_tts\source checkout --detach 074ca6dc9e80a2f424f1f74b48bdd7d3fea531cc
   git -C feiyu-voice\runtime_tts\source submodule update --init --recursive

   # 3. 使用 uv 创建 Python 3.11 虚拟环境并安装 CUDA PyTorch 与依赖
   uv venv --seed --python 3.11 feiyu-voice\runtime_tts\venv
   uv pip install --python feiyu-voice\runtime_tts\venv\Scripts\python.exe --index-url https://download.pytorch.org/whl/cu128 torch==2.11.0+cu128 torchaudio==2.11.0+cu128
   uv pip install --python feiyu-voice\runtime_tts\venv\Scripts\python.exe -r feiyu-voice\server\runtime_profiles\requirements-tts.txt fastapi "uvicorn[standard]"
   ```
2. **下载官方微调模型权重**：
   - 从魔搭社区下载 [`Esmerubphire/FeiyuVoice-CosyVoice3`](https://modelscope.cn/models/Esmerubphire/FeiyuVoice-CosyVoice3)（约 6.94 GB，含 `feiyu_cute_F6_0040.pt`、`llm.pt` 与 `manifest.json`）放到 `feiyu-voice\server\models\FeiyuVoice-CosyVoice3\`。
3. **放入常驻低延迟 HTTP 服务端脚本**：
   - 将本仓库提供的 [`scripts/feiyu_live_tts_server.py`](./scripts/feiyu_live_tts_server.py) 复制到 `feiyu-voice\server\feiyu_live_tts_server.py`（已内置 TF32 加速、启动时 `add_zero_shot_spk` 说话人特征预缓存与尾段防吞字静音补齐，RTX 4060 冷启动约 9 秒、单句合成约 1.7~2.9 秒）。
4. **一键启动并切换**：
   - 在大肥鱼控制台 **「🤖 AI 弹幕语音」** → 将语音引擎切换为 **「🐋 本地 FeiyuVoice CosyVoice3」** → 点击 **「🚀 启动语音服务」**（或双击 `启动大肥鱼专属语音服务.bat`），待按钮自动变绿显示 **`🟢 已就绪`** 后即可选择 `cute` / `gentle` 声线试听！

> ⚠️ 音色合规提示：`FeiyuVoice-CosyVoice3` 与 `YinZilu/da-fei-yu-girl-voice-zh` 仅限非商业个人娱乐与技术交流用途，使用大肥鱼专属音色时请遵守原仓库许可并署名致谢。

---

## ⚙️ `dafeiyu3.0` 默认配置

| 配置项 | 默认值 | 说明 |
| --- | --- | --- |
| 默认敲击形态 | `layered`（Q 版大肥鱼桌台 / 手柄态） | 按 `Ctrl+Q` 切换渐进冒火态；碰手柄自动切换双手握柄 |
| 全局手柄映射 | 开启（`true` · Xbox 图标） | 支持 Xbox / PS / Switch 图标风格切换 |
| 桌台水平镜像 | 开启（`true`） | 贴合自然左右手视角（手柄态自动不镜像） |
| 渐进冒火速度阈值 | `3.0 / 7.0 / 12.5` 字/秒 | 严肃 / 冒小火 / 头顶大火三阶段阈值 |
| 空闲切回日常延迟 | `5.0` 秒 | 停止输入后自动切回大肥鱼日常动画 |
| 桌宠默认缩放 | `110%`（`1.1`） | 控制台支持 `60% ~ 150%` 调节 |
| DeepSeek 默认模型 | `deepseek-flash`（DeepSeek-V4.1-Flash） | 约 1.2s 极速回复；可一键切换 `deepseek-v4-pro` |
| AI 回复冷却间隔 | `4` 秒 | 避免刷屏，主播本人或点名「大肥鱼」优先回复 |
| 聊天框默认样式 & 字号 | `neon_ocean`（深海霓虹）· `19px` | 支持 5 套主题与 `14~28px` 实时调节 |
| 默认语音引擎 | `browser_anime`（内置二次元少女调音） | 免部署 0 显存；音量 `50%`、语速 `1.1x` |
| 抖音直播捕获背景 | 绿幕（`#00FF00`） | 支持品红 / 蓝幕 / 纯黑一键切换，开窗自动起弹幕监听 |
| 本地直播服务端口 | `19800` | OBS 地址 `http://127.0.0.1:19800/obs` |

---

## 🛠️ 从源码构建

需要本地安装 Node.js 20+ 与 Rust 工具链：

```powershell
# 1. 安装前端依赖
npm install

# 2. 本地调试构建（输出到 app/fatfish-pet.exe）
.\build-local.ps1

# 3. 发布版 Release 优化构建
.\build-local.ps1 -Release
```

---

## 📄 开源说明

- 本项目代码遵循 MIT 协议开源。
- `pet-assets/` 中的原版大肥鱼透明 WebM 动画、表情包与音效源自 [`PC2005-cloud/dsh-pet`](https://github.com/PC2005-cloud/dsh-pet)（MIT 协议）。
- 本地进阶大肥鱼语音方案致谢 [`Esmerubphire/astrbot_plugin_feiyu_voice`](https://github.com/Esmerubphire/astrbot_plugin_feiyu_voice) 与 [`YinZilu/da-fei-yu-girl-voice-zh`](https://modelscope.cn/datasets/YinZilu/da-fei-yu-girl-voice-zh)（CC BY-NC 4.0）。
