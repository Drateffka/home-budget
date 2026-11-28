export function sanitizeAmount(value: string, decimals: number): string {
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
  return result;
}

export function amountMask(node: HTMLInputElement, decimals = 2) {
  const onBeforeInput = (event: InputEvent) => {
    if (event.data && !/^[\d.,\s]*$/.test(event.data)) event.preventDefault();
  };
  const onInput = () => {
    const clean = sanitizeAmount(node.value, decimals);
    if (clean !== node.value) {
      node.value = clean;
      node.dispatchEvent(new Event('input', { bubbles: true }));
    }
  };
  node.addEventListener('beforeinput', onBeforeInput);
  node.addEventListener('input', onInput);
  return {
    destroy() {
      node.removeEventListener('beforeinput', onBeforeInput);
      node.removeEventListener('input', onInput);
    },
  };
}
