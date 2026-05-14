import { useEffect, useState } from "react";

function currentDocumentVisible(): boolean {
  return document.visibilityState !== "hidden";
}

export function useDocumentVisibility(): boolean {
  const [isDocumentVisible, setIsDocumentVisible] = useState(currentDocumentVisible);

  useEffect(() => {
    function handleVisibilityChange() {
      setIsDocumentVisible(currentDocumentVisible());
    }

    document.addEventListener("visibilitychange", handleVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    };
  }, []);

  return isDocumentVisible;
}
