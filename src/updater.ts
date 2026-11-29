// 检查更新：updater 状态文案、GitHub Release 地址和下载超时。
export const updaterStatusText = {
  zh: {
    available: "发现新版本 {version}，正在准备下载",
    confirmInstall: "发现新版本 {version}。是否现在下载并安装？",
    cancelled: "已取消更新",
    downloading: "正在下载更新...",
    downloadingProgress: "正在下载更新 {progress}%",
    installing: "正在安装更新...",
    restarting: "更新已安装，正在重启..."
  },
  ja: {
    available: "新しいバージョン {version} を見つけました。ダウンロードを準備しています",
    confirmInstall: "新しいバージョン {version} があります。今すぐダウンロードしてインストールしますか？",
    cancelled: "更新をキャンセルしました",
    downloading: "更新をダウンロードしています...",
    downloadingProgress: "更新をダウンロードしています {progress}%",
    installing: "更新をインストールしています...",
    restarting: "更新をインストールしました。再起動しています..."
  },
  en: {
    available: "Version {version} is available. Preparing download",
    confirmInstall: "Version {version} is available. Download and install it now?",
    cancelled: "Update cancelled",
    downloading: "Downloading update...",
    downloadingProgress: "Downloading update {progress}%",
    installing: "Installing update...",
    restarting: "Update installed. Restarting..."
  }
} as const;

export const RELEASES_API_URL = "https://api.github.com/repos/xy-tsuki/deadline-panel/releases/latest";

export const UPDATE_DOWNLOAD_TIMEOUT_MS = 180_000;

export interface LatestReleaseResponse {
  tag_name?: string;
  html_url?: string;
}

export function formatTemplate(template: string, values: Record<string, string>): string {
  return Object.entries(values).reduce((result, [key, value]) => result.split(`{${key}}`).join(value), template);
}
