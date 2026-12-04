let guard: (() => Promise<boolean>) | null = null;

export function guardLeaving(confirm: () => Promise<boolean>) {
  guard = confirm;
  return () => {
    if (guard === confirm) guard = null;
  };
}

export function isLeavingGuarded(): boolean {
  return guard !== null;
}

export async function confirmLeaving(): Promise<boolean> {
  return guard ? guard() : true;
}
