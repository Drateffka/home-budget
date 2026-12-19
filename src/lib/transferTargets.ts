type Target = { name: string; investment_name?: string | null };

export function targetName(account: Target): string {
  return account.investment_name ?? account.name;
}

export function transferGroups<T extends Target>(accounts: T[]): { accounts: T[]; investments: T[] } {
  return {
    accounts: accounts.filter((account) => !account.investment_name),
    investments: accounts.filter((account) => !!account.investment_name),
  };
}
