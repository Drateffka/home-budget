import type { AccountInput, AccountType } from './api';
import { amountInput, parseAmount } from './format';

type LoanDirection = AccountInput['loan_direction'];

export function parseOpeningBalance(text: string, type: AccountType, direction: LoanDirection): number | null {
  const compact = text.replace(/\s/g, '');
  if (compact === '') return 0;
  const hasMinus = type !== 'loan' && /^[-−]/.test(compact);
  const unsigned = hasMinus ? compact.slice(1) : compact;
  if (!/^[\d.,]+$/.test(unsigned)) return null;
  const amount = parseAmount(unsigned);
  if (amount === null || !Number.isSafeInteger(amount)) return null;
  const negative = type === 'loan' ? direction === 'borrowed' : hasMinus;
  return negative && amount !== 0 ? -amount : amount;
}

export function openingBalanceText(balance: number, type: AccountType): string {
  return amountInput(type === 'loan' ? Math.abs(balance) : balance);
}

export function openingBalanceForType(
  balance: number | null,
  text: string,
  direction: LoanDirection,
  from: AccountType,
  to: AccountType,
): { text: string; direction: LoanDirection } {
  if (balance === null || (from === 'loan') === (to === 'loan')) return { text, direction };
  if (from === 'loan') return { text: balance < 0 ? `-${text}` : text, direction };
  const unsignedText = text.replace(/[-−]/, '');
  if (balance < 0) return { text: unsignedText, direction: 'borrowed' };
  if (balance > 0 && direction === 'borrowed') return { text: unsignedText, direction: null };
  return { text: unsignedText, direction };
}
