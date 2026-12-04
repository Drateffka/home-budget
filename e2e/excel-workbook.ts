import { crc32, deflateRawSync } from 'node:zlib';

export type Value = string | number | { date: string } | null;

export interface TableData {
  name: string;
  headers: string[];
  rows: Value[][];
}

export interface SheetData {
  name: string;
  tables: TableData[];
}

const main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main';
const relationships = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const packageRelationships = 'http://schemas.openxmlformats.org/package/2006/relationships';
const declaration = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>';
const firstRow = 5;

function escaped(text: string) {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

function columnLetters(index: number) {
  let letters = '';
  for (let number = index + 1; number > 0; number = Math.floor((number - 1) / 26)) letters = String.fromCharCode(65 + ((number - 1) % 26)) + letters;
  return letters;
}

function excelDay(date: string) {
  return Math.round((Date.UTC(+date.slice(0, 4), +date.slice(5, 7) - 1, +date.slice(8, 10)) - Date.UTC(1899, 11, 30)) / 86_400_000);
}

function cellXml(reference: string, value: Value) {
  if (value === null) return '';
  if (typeof value === 'number') return `<c r="${reference}"><v>${value}</v></c>`;
  if (typeof value === 'string') return `<c r="${reference}" t="inlineStr"><is><t xml:space="preserve">${escaped(value)}</t></is></c>`;
  return `<c r="${reference}" s="1"><v>${excelDay(value.date)}</v></c>`;
}

function links(targets: [string, string][]) {
  const items = targets.map(([kind, target], index) => `<Relationship Id="rId${index + 1}" Type="${relationships}/${kind}" Target="${target}"/>`).join('');
  return `${declaration}<Relationships xmlns="${packageRelationships}">${items}</Relationships>`;
}

function sheetParts(sheet: SheetData, firstTableNumber: number) {
  const rows = new Map<number, string>();
  const tables: string[] = [];
  let column = 1;
  for (const table of sheet.tables) {
    const lines: Value[][] = [table.headers, ...table.rows];
    lines.forEach((line, offset) => {
      const number = firstRow + offset;
      const cells = line.map((value, index) => cellXml(`${columnLetters(column + index)}${number}`, value)).join('');
      rows.set(number, (rows.get(number) ?? '') + cells);
    });
    const reference = `${columnLetters(column)}${firstRow}:${columnLetters(column + table.headers.length - 1)}${firstRow + lines.length - 1}`;
    const columns = table.headers.map((header, index) => `<tableColumn id="${index + 1}" name="${escaped(header)}"/>`).join('');
    const id = firstTableNumber + tables.length;
    tables.push(
      `${declaration}<table xmlns="${main}" id="${id}" name="${escaped(table.name)}" displayName="${escaped(table.name)}" ref="${reference}"><tableColumns count="${table.headers.length}">${columns}</tableColumns></table>`,
    );
    column += table.headers.length + 1;
  }
  const rowXml = [...rows.entries()].sort(([a], [b]) => a - b).map(([number, cells]) => `<row r="${number}">${cells}</row>`).join('');
  return { xml: `${declaration}<worksheet xmlns="${main}"><sheetData>${rowXml}</sheetData></worksheet>`, tables };
}

function zip(files: [string, string][]) {
  const locals: Buffer[] = [];
  const directory: Buffer[] = [];
  let offset = 0;
  for (const [name, content] of files) {
    const fileName = Buffer.from(name, 'utf-8');
    const data = Buffer.from(content, 'utf-8');
    const packed = deflateRawSync(data);
    const header = Buffer.alloc(26);
    header.writeUInt16LE(20, 0);
    header.writeUInt16LE(0x800, 2);
    header.writeUInt16LE(8, 4);
    header.writeUInt16LE(0x21, 8);
    header.writeUInt32LE(crc32(data), 10);
    header.writeUInt32LE(packed.length, 14);
    header.writeUInt32LE(data.length, 18);
    header.writeUInt16LE(fileName.length, 22);
    const local = Buffer.concat([Buffer.from('PK\x03\x04', 'latin1'), header, fileName, packed]);
    const tail = Buffer.alloc(14);
    tail.writeUInt32LE(offset, 10);
    directory.push(Buffer.concat([Buffer.from('PK\x01\x02\x14\x00', 'latin1'), header, tail, fileName]));
    locals.push(local);
    offset += local.length;
  }
  const central = Buffer.concat(directory);
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06', 'latin1');
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(central.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, central, end]);
}

export function workbook(sheets: SheetData[]): Buffer {
  const files: [string, string][] = [];
  const sheetLinks: [string, string][] = [];
  let tableNumber = 0;
  const sheetList = sheets
    .map((sheet, index) => {
      const id = index + 1;
      const { xml, tables } = sheetParts(sheet, tableNumber + 1);
      files.push([`xl/worksheets/sheet${id}.xml`, xml]);
      sheetLinks.push(['worksheet', `worksheets/sheet${id}.xml`]);
      const tableLinks: [string, string][] = [];
      for (const table of tables) {
        tableNumber += 1;
        files.push([`xl/tables/table${tableNumber}.xml`, table]);
        tableLinks.push(['table', `../tables/table${tableNumber}.xml`]);
      }
      if (tableLinks.length) files.push([`xl/worksheets/_rels/sheet${id}.xml.rels`, links(tableLinks)]);
      return `<sheet name="${escaped(sheet.name)}" sheetId="${id}" r:id="rId${id}"/>`;
    })
    .join('');
  files.push(['_rels/.rels', links([['officeDocument', 'xl/workbook.xml']])]);
  files.push(['xl/_rels/workbook.xml.rels', links(sheetLinks)]);
  files.push(['xl/workbook.xml', `${declaration}<workbook xmlns="${main}" xmlns:r="${relationships}"><workbookPr/><sheets>${sheetList}</sheets></workbook>`]);
  files.push(['xl/styles.xml', `${declaration}<styleSheet xmlns="${main}"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>`]);
  return zip(files);
}
