import { useEffect, type RefObject } from "react";

const focusableSelector = [
  "a[href]",
  "button:not([disabled])",
  "textarea:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

export function useDrawerA11y(
  drawerRef: RefObject<HTMLElement | null>,
  isOpen: boolean,
  onClose: () => void,
) {
  useEffect(() => {
    if (!isOpen) {
      return;
    }

    const drawerElement = drawerRef.current;
    if (!drawerElement) {
      return;
    }
    const activeDrawer: HTMLElement = drawerElement;

    const previouslyFocused =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    focusFirstElement(activeDrawer);

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
        return;
      }

      if (event.key !== "Tab") {
        return;
      }

      const focusableElements = getFocusableElements(activeDrawer);
      if (focusableElements.length === 0) {
        event.preventDefault();
        activeDrawer.focus();
        return;
      }

      const firstElement = focusableElements[0];
      const lastElement = focusableElements[focusableElements.length - 1];
      const activeElement = document.activeElement;
      const focusIsOutside =
        !(activeElement instanceof Node) || !activeDrawer.contains(activeElement);

      if (event.shiftKey) {
        if (activeElement === firstElement || focusIsOutside) {
          event.preventDefault();
          lastElement.focus();
        }
        return;
      }

      if (activeElement === lastElement) {
        event.preventDefault();
        firstElement.focus();
      }
    }

    activeDrawer.addEventListener("keydown", handleKeyDown);

    return () => {
      activeDrawer.removeEventListener("keydown", handleKeyDown);
      if (previouslyFocused && document.contains(previouslyFocused)) {
        previouslyFocused.focus();
      }
    };
  }, [drawerRef, isOpen, onClose]);
}

function focusFirstElement(drawer: HTMLElement) {
  const firstElement = getFocusableElements(drawer)[0];
  if (firstElement) {
    firstElement.focus();
    return;
  }

  drawer.focus();
}

function getFocusableElements(drawer: HTMLElement) {
  return Array.from(drawer.querySelectorAll<HTMLElement>(focusableSelector)).filter(
    (element) => !element.hasAttribute("disabled") && element.tabIndex !== -1,
  );
}
