import { useEffect, useState } from "react";
import { getAutostartEnabled, isTauriRuntime, setAutostartEnabled } from "../runtime/tauri";

export function AutostartSetting() {
  const [isAvailable] = useState(() => isTauriRuntime());
  const [isEnabled, setIsEnabled] = useState(false);
  const [isPending, setIsPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!isAvailable) return;

    let isMounted = true;
    void getAutostartEnabled()
      .then((enabled) => {
        if (isMounted) setIsEnabled(enabled);
      })
      .catch(() => {
        if (isMounted) setMessage("无法读取开机启动状态");
      });

    return () => {
      isMounted = false;
    };
  }, [isAvailable]);

  if (!isAvailable) {
    return null;
  }

  async function handleToggle(nextEnabled: boolean) {
    setIsPending(true);
    setMessage(null);
    try {
      const confirmed = await setAutostartEnabled(nextEnabled);
      setIsEnabled(confirmed);
      setMessage(confirmed ? "已开启开机启动" : "已关闭开机启动");
    } catch {
      setMessage("开机启动设置失败");
    } finally {
      setIsPending(false);
    }
  }

  return (
    <section className="panel-section setting-row">
      <div>
        <p className="setting-title">开机启动</p>
        <p className="setting-copy">打开电脑后自动显示右下角 Deadline 小条。</p>
        {message ? <p className="setting-message">{message}</p> : null}
      </div>
      <label className="switch" aria-label="开机启动">
        <input
          type="checkbox"
          checked={isEnabled}
          disabled={isPending}
          onChange={(event) => void handleToggle(event.target.checked)}
        />
        <span />
      </label>
    </section>
  );
}
