export interface AmountMaskOptions {
  decimals?: number;
  signed?: boolean;
}

export interface AmountLimits {
  decimals: number;
  signed: boolean;
  maxLength: number;
}

export interface AmountSelection {
  value: string;
  start: number;
  end: number;
}

const maxExactDigits = 15;
const plainAmount = /^(?<sign>[-−]?)[ \u00a0\u202f]*(?<integer>\d+)(?:(?<separator>[.,])(?<fraction>\d+))?$/;
const groupedAmount =
  /^(?<sign>[-−]?)[ \u00a0\u202f]*(?<integer>[1-9]\d{0,2}(?<group>[ \u00a0\u202f.,])\d{3}(?:\k<group>\d{3})*)(?:(?!\k<group>)(?<separator>[.,])(?<fraction>\d+))?$/;

export function readWholeAmount(text: string): string | null {
  const parts = (text.match(plainAmount) ?? text.match(groupedAmount))?.groups;
  if (!parts) return null;
  return parts.sign + parts.integer.replace(/\D/g, '') + (parts.separator ?? '') + (parts.fraction ?? '');
}

export function readInsertedText({ value, start, end }: AmountSelection, inserted: string, limits: AmountLimits): string | null {
  const before = value.slice(0, start);
  const after = value.slice(end);
  const trimmed = inserted.trim();
  const replacesWholeAmount = /^[-−]?$/.test(before + after);
  const isDigitsOrMinus = /^(?:[-−]|[-−]?\d+)$/.test(trimmed);
  const text = isDigitsOrMinus ? trimmed : replacesWholeAmount ? readWholeAmount(trimmed) : null;
  if (text === null) return null;
  const result = before + text + after;
  const integerDigits = result.split(/[.,]/)[0].replace(/^[-−]?0*/, '').length;
  if (result.length > limits.maxLength || integerDigits + limits.decimals > maxExactDigits) return null;
  return sanitizeAmount(result, limits.decimals, limits.signed) === result ? text : null;
}

export function acceptsAmountInsert(value: string, start: number, end: number, inserted: string, signed: boolean): boolean {
  if (!signed) return /^[\d.,\s]*$/.test(inserted);
  return /^\s*[-−]?[\d.,\s]*$/.test(value.slice(0, start) + inserted + value.slice(end));
}

export function sanitizeAmount(value: string, decimals: number, signed = false): string {
  const sign = signed ? (value.match(/^\s*([-−])/)?.[1] ?? '') : '';
  let result = '';
  let separatorSeen = false;
  let fraction = 0;
  for (const char of value) {
    if (char >= '0' && char <= '9') {
      if (separatorSeen) {
        if (fraction >= decimals) continue;
        fraction += 1;
      }
      result += char;
    } else if ((char === ',' || char === '.') && !separatorSeen && decimals > 0) {
      separatorSeen = true;
      result += result === '' ? `0${char}` : char;
    }
  }
  return sign + result;
}

export function amountMask(node: HTMLInputElement, options: AmountMaskOptions = {}) {
  let { decimals = 2, signed = false } = options;
  const selection = (): AmountSelection => {
    const start = node.selectionStart ?? node.value.length;
    return { value: node.value, start, end: node.selectionEnd ?? start };
  };
  const readInserted = (text: string) =>
    readInsertedText(selection(), text, { decimals, signed, maxLength: node.maxLength < 0 ? Infinity : node.maxLength });
  const onPaste = (event: ClipboardEvent) => {
    event.preventDefault();
    const text = readInserted(event.clipboardData?.getData('text/plain') ?? '');
    if (text !== null) document.execCommand('insertText', false, text);
  };
  const refuseDrag = (event: DragEvent) => {
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'none';
  };
  const onBeforeInput = (event: InputEvent) => {
    if (event.inputType === 'insertFromDrop' || (!event.data && /^(insertFrom(?!Composition)|insertReplacementText|deleteByDrag)/.test(event.inputType))) {
      event.preventDefault();
    }
    if (!event.data) return;
    const { value, start, end } = selection();
    const accepted = event.data.length === 1 ? acceptsAmountInsert(value, start, end, event.data, signed) : readInserted(event.data) === event.data;
    if (!accepted) event.preventDefault();
  };
  const onInput = () => {
    const clean = sanitizeAmount(node.value, decimals, signed);
    if (clean !== node.value) {
      node.value = clean;
      node.dispatchEvent(new Event('input', { bubbles: true }));
    }
  };
  node.addEventListener('paste', onPaste);
  node.addEventListener('dragstart', refuseDrag);
  node.addEventListener('dragover', refuseDrag);
  node.addEventListener('drop', refuseDrag);
  node.addEventListener('beforeinput', onBeforeInput);
  node.addEventListener('input', onInput);
  return {
    update(next: AmountMaskOptions) {
      ({ decimals = 2, signed = false } = next);
    },
    destroy() {
      node.removeEventListener('paste', onPaste);
      node.removeEventListener('dragstart', refuseDrag);
      node.removeEventListener('dragover', refuseDrag);
      node.removeEventListener('drop', refuseDrag);
      node.removeEventListener('beforeinput', onBeforeInput);
      node.removeEventListener('input', onInput);
    },
  };
}
