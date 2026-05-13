import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

export function useTauriWindowFocus(defaultValue = true) {
  const [isFocused, setIsFocused] = useState(defaultValue);

  useEffect(() => {
    let disposed = false;
    let unlisten: null | (() => void) = null;

    const setup = async () => {
      unlisten = await listen<boolean>("window-focus-change", (event) => {
        setIsFocused(event.payload);
      });

      if (disposed) {
        unlisten();
      }
    };

    void setup();

    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  return isFocused;
}
