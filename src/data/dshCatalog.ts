export interface AnimCategory {
  id: string;
  weight: number;
  noMirror?: boolean;
  actions: string[];
}

export interface MemeMeta {
  name: string;
  caption: string;
}

export const IDLE_ANIMS = ['待机呼吸休闲'];
export const TURN_ANIMS = ['东张西望'];
export const DRAG_ANIMS = ['被鼠标拖拽悬空反馈'];
export const CLICK_ANIMS = [
  '点击回应-开心跃动',
  '点击回应-害羞惊讶',
  '点击回应-傲娇生气',
  '点击回应-挠痒咯咯笑',
  '点击回应-元气挥手',
];
export const MOVE_ANIMS = ['螃蟹走路', '原地漂浮踏步', '原地左转奔跑'];
export const SLEEP_SET = {
  start: '睡觉-开始',
  loop: '睡觉-循环',
  end: '睡觉-起来',
};

export const CUSTOM_FX_ANIMS: Record<
  string,
  { baseWebm: string; fx: 'fiery_progressive'; label: string }
> = {
  '🔥 渐进冒火敲电脑': {
    baseWebm: '写代码',
    fx: 'fiery_progressive',
    label: '🔥 渐进冒火敲电脑（随输入速度：微笑 → 严肃 → 头顶冒火）',
  },
};

export const CUSTOM_SPRITE_ANIMS = Object.keys(CUSTOM_FX_ANIMS);

export const LIFE_CATEGORIES: AnimCategory[] = [
  {
    id: '小动作',
    weight: 20,
    actions: [
      '悠闲哼歌',
      '超大伸懒腰',
      '原地敲击桌面互动',
      '原地重力下蹲压缩',
      '哈欠连天',
      '原地小憩沉眠',
      '女仆屈膝礼仪',
      '被吓一跳',
      '小幅度原地360度旋转展示',
      '偷吃零食被抓住',
      '用鲸鱼尾巴拍打地面',
      '打瞌睡被惊醒',
      '照镜子',
      '整体换装试色',
      '轻快记录',
      '写代码',
      '摇扇纳凉',
      '晨间刷牙',
    ],
  },
  {
    id: '玩耍',
    weight: 20,
    actions: [
      '原地专心玩魔方',
      '原地蹲下玩玩具汽车',
      '鲸鱼吐泡泡特效',
      '原地跳跃抓碎头顶物品',
      '玩游戏气急败坏',
      '玩水枪',
      '小提琴演奏',
      '蓝鲸现世',
      '优雅女仆舞',
      '轻快摇摆舞',
      '可爱宅舞',
      '吹气球',
      '动物环绕',
      '放风筝',
      '拆礼物',
      '变鸽子',
      '扑克魔术',
      '抽陀螺',
      '吹笛子',
      '蝴蝶蜜蜂环绕头顶开花',
      '撸猫',
      '凭空生花',
      '骑木马',
      '三球抛接',
      '踢毽子',
      '下五子棋',
      '荡秋千',
    ],
  },
  {
    id: '吃什么',
    weight: 16,
    actions: [
      '吃白饭',
      '大口吃零食',
      '吃Token',
      '吃早餐',
      '吃午餐',
      '吃晚餐',
      '吃冰淇淋融化',
      '吃大闸蟹',
      '吃糖葫芦',
      '吃长寿面',
      '吃西瓜',
      '涮火锅',
    ],
  },
  {
    id: '时节',
    weight: 14,
    actions: [
      '被落叶淹没',
      '中秋赏月吃月饼',
      '堆雪人',
      '放烟花',
      '吃粽子',
      '吃年糕',
      '吃青团',
      '吃腊八粥',
      '吃重阳糕',
      '收红包',
      '写福字',
      '穿针乞巧',
      '舞狮头',
      '讨糖南瓜灯',
      '插茱萸赏菊',
      '放河灯',
      '萌化小幽灵',
      '装点圣诞树',
      '放孔明灯',
      '吃汤圆',
      '吃饺子',
    ],
  },
  {
    id: '文字',
    weight: 10,
    noMirror: true,
    actions: ['是啊，吃什么', '深度思考碎碎念'],
  },
];

export const MEME_CATALOG: MemeMeta[] = [
  { name: 'Ciallo', caption: 'Ciallo～ 主人今天也要元气满满！' },
  { name: '吃白饭的大肥鱼', caption: '躺平扒白饭，摸鱼真快乐~' },
  { name: '可爱', caption: '今天也是可可爱爱的大肥鱼！' },
  { name: '厉害了我的鲸', caption: '太强啦，给主人竖个大拇指！' },
  { name: '大的要来啦', caption: '滴呜滴呜——大的要来啦！' },
  { name: '大的药来了', caption: '重磅猛料登场！' },
  { name: '压力一只大肥鱼', caption: '手速太快啦，大肥鱼冒汗了！' },
  { name: '吃饱饱摸肚子', caption: '吃饱饱，惬意歇一会儿~' },
  { name: '誓死践行开源精神', caption: '誓死践行开源精神！敬礼！' },
  { name: '深度睡眠', caption: 'Zzz... 主人不敲键盘我就先眯会儿' },
  { name: '先养着吧', caption: '虽然不知道有什么用，先养着吧~' },
  { name: 'token给妈妈保管', caption: 'Token 先交给我保管吧~' },
  { name: '电死你', caption: '再摸鱼就要放电提醒你咯！' },
  { name: '哦鲸鲸', caption: '哦鲸鲸……（死鱼眼凝视）' },
  { name: '大烧货', caption: '疯狂思考中，CPU 在冒烟啦！' },
  { name: '就一碗', caption: '我就吃一碗，真的就一大碗！' },
  { name: '要不直接骂他', caption: '谁惹主人不开心了？我替你出气！' },
  { name: '死掉了', caption: '累瘫了……灵魂出窍中……' },
  { name: '假如给我三天多模态', caption: '渴望多模态的鲸伦凯勒~' },
  { name: '黎曼猜想没证明喵', caption: '这道题太难啦，还没证明喵！' },
  { name: '除了调情没啥用', caption: '主打一个情绪价值陪伴~' },
  { name: '我不更新你们用什么', caption: '催更警告！马上去写代码！' },
  { name: '哪来的电脑病毒', caption: '警惕可疑操作！' },
  { name: '鱼片有资源吗', caption: '星星眼：今天有什么好玩的？' },
  { name: '大师这个区是什么意思', caption: '虚心求教中…这个怎么念呀？' },
  { name: '就骚了怎么滴吧', caption: '叉腰理直气壮！' },
  { name: '完蛋了把黄油删了', caption: '等等！刚按了 Delete 吗？！' },
];

export const LIVE_REACTION_PRESETS = [
  {
    id: 'gift_whale',
    title: '🎁 收到大礼（钱袋满溢）',
    payload: {
      kind: 'gift' as const,
      animation: '余额-钱袋满溢',
      meme: '厉害了我的鲸',
      text: '谢谢老板投喂！大肥鱼今天加餐啦！',
      durationMs: 7500,
    },
  },
  {
    id: 'superchat_fireworks',
    title: '🎆 醒目留言 / 放烟花',
    payload: {
      kind: 'danmaku' as const,
      animation: '放烟花',
      meme: '大的要来啦',
      text: '哇塞！直播间放烟花庆祝咯！',
      durationMs: 7500,
    },
  },
  {
    id: 'summon_whale',
    title: '🐋 蓝鲸现世（大特效）',
    payload: {
      kind: 'gift' as const,
      animation: '蓝鲸现世',
      meme: '誓死践行开源精神',
      text: '蓝鲸现世！欢迎新来的小伙伴！',
      durationMs: 7500,
    },
  },
  {
    id: 'danmaku_moyu',
    title: '🍚 弹幕喊摸鱼（吃白饭）',
    payload: {
      kind: 'danmaku' as const,
      animation: '吃白饭',
      meme: '吃白饭的大肥鱼',
      text: '被弹幕发现摸鱼了，继续干饭！',
      durationMs: 6500,
    },
  },
  {
    id: 'game_rage',
    title: '🎮 游戏破防 / 压力山大',
    payload: {
      kind: 'danmaku' as const,
      animation: '玩游戏气急败坏',
      meme: '压力一只大肥鱼',
      text: '这波不算！再来一把！',
      durationMs: 6500,
    },
  },
];
