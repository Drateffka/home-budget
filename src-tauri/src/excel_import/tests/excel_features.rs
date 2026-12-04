use super::*;

const NAMESPACES: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="x14ac x15 xr xr3" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac" xmlns:x15="http://schemas.microsoft.com/office/spreadsheetml/2010/11/main" xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" xmlns:xr3="http://schemas.microsoft.com/office/spreadsheetml/2016/revision3" xr:uid="{00000000-0001-0000-0000-000000000000}""#;

const WORKBOOK_BODY: &str = r#"<fileVersion appName="xl" lastEdited="7" lowestEdited="7" rupBuild="1"/><workbookPr codeName="BookA" defaultThemeVersion="166925"/>
<mc:AlternateContent><mc:Choice Requires="x15"><x15ac:absPath url="Example" xmlns:x15ac="http://schemas.microsoft.com/office/spreadsheetml/2010/11/ac"/></mc:Choice></mc:AlternateContent>
<xr:revisionPtr revIDLastSave="0" documentId="8_{00000000-0000-0000-0000-000000000000}"/>
<workbookProtection workbookAlgorithmName="SHA-512" workbookHashValue="AAAA==" workbookSaltValue="AAAA==" workbookSpinCount="100000" lockStructure="1"/>
<bookViews><workbookView xWindow="-120" yWindow="-120" windowWidth="100" windowHeight="100" activeTab="1"/></bookViews>
<sheets><sheet name="Sheet A" sheetId="7" r:id="rId3"/><sheet name="Chart A" sheetId="8" state="hidden" r:id="rId2"/></sheets>
<definedNames><definedName name="_xlnm.Print_Area" localSheetId="0">'Sheet A'!$A$1:$F$9</definedName><definedName name="ListA">TableA[Column 1 &amp; more]</definedName></definedNames>
<calcPr calcId="191029" fullCalcOnLoad="1"/>
<extLst><ext uri="{140A7094-0E35-4892-8432-C4D2E57EDEB5}"><x15:workbookPr chartTrackingRefBase="1"/></ext></extLst></workbook>"#;

const SHEET_BODY: &str = r##"<sheetPr codeName="SheetA"><tabColor theme="4" tint="0.39997558519241921"/></sheetPr><dimension ref="A1:F9"/>
<sheetViews><sheetView showGridLines="0" workbookViewId="0"><pane ySplit="3" topLeftCell="A4" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft" activeCell="B4" sqref="B4:B7"/></sheetView></sheetViews>
<sheetFormatPr defaultRowHeight="15" x14ac:dyDescent="0.25"/><cols><col min="2" max="5" width="12.5" style="1" customWidth="1"/></cols>
<sheetData>
<row r="1" spans="1:6" s="2" customFormat="1" ht="21" x14ac:dyDescent="0.35"><c r="A1" s="2" t="s"><v>2</v></c><c r="B1" s="2"/></row>
<row r="3" spans="1:6" x14ac:dyDescent="0.25"><c r="B3" s="1" t="s"><v>0</v></c><c r="C3" t="s"><v>1</v></c><c r="D3" t="s"><v>3</v></c><c r="E3" t="s"><v>4</v></c></row>
<row r="4" spans="1:6" x14ac:dyDescent="0.25"><c r="B4" t="s"><v>5</v></c><c r="C4" s="1"><v>46023</v></c><c r="D4" s="3"><v>100.5</v></c><c r="E4" s="3"><f>TableA[[#This Row],[Column 3]]*2</f><v>201</v></c></row>
<row r="6" spans="1:6" hidden="1" x14ac:dyDescent="0.25"><c r="B6" t="str"><f t="shared" ref="B6:B7" si="0">"a"&amp;"b"</f><v>ab</v></c><c r="C6" s="4"><v>46081.5</v></c><c r="D6" s="3"/><c r="E6" t="e"><f>TableA[[#This Row],[Column 3]]/0</f><v>#DIV/0!</v></c></row>
<row r="7" spans="1:6" x14ac:dyDescent="0.25"><c r="B7" t="s"><v>6</v></c><c r="D7" cm="1"><f t="array" ref="D7">SUM(D4:D6)</f><v>100.5</v></c><c r="E7" t="b"><v>1</v></c></row>
<row r="8" spans="1:6" x14ac:dyDescent="0.25"><c r="B8" t="s"><v>2</v></c><c r="E8" s="3"><f>SUBTOTAL(109,TableA[Column 4])</f><v>201</v></c></row>
</sheetData>
<sheetProtection algorithmName="SHA-512" hashValue="AAAA==" saltValue="AAAA==" spinCount="100000" sheet="1" objects="1" scenarios="1"/>
<mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>
<conditionalFormatting sqref="D4:D7"><cfRule type="colorScale" priority="1"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFF8696B"/><color rgb="FF63BE7B"/></colorScale></cfRule></conditionalFormatting>
<conditionalFormatting sqref="E4:E7"><cfRule type="cellIs" dxfId="0" priority="2" operator="greaterThan"><formula>0</formula></cfRule></conditionalFormatting>
<dataValidations count="1"><dataValidation type="list" allowBlank="1" showInputMessage="1" sqref="B4:B7" xr:uid="{00000000-0002-0000-0000-000000000000}"><formula1>ListA</formula1></dataValidation></dataValidations>
<hyperlinks><hyperlink ref="A1" r:id="rId4"/></hyperlinks><pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>
<drawing r:id="rId2"/><legacyDrawing r:id="rId3"/>
<mc:AlternateContent><mc:Choice Requires="x14"><controls><control shapeId="1" r:id="rId5" name="Button A"/></controls></mc:Choice><mc:Fallback/></mc:AlternateContent>
<tableParts count="1"><tablePart r:id="rId1"/></tableParts>
<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:dataValidations count="1" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidation type="list" allowBlank="1"><x14:formula1><xm:f>Other!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>C4:C7</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst></worksheet>"##;

const STRINGS: &str = r#"<si><t>Column 1 &amp; more</t></si><si><t xml:space="preserve">Column
2 </t></si><si><t>Outside</t></si><si><t>Column 3</t></si><si><t>Column 4</t></si>
<si><r><t xml:space="preserve">Zażółć </t></r><r><rPr><b/><sz val="11"/><color theme="1"/><rFont val="Calibri"/><family val="2"/><scheme val="minor"/></rPr><t>gęślą</t></r><r><rPr><sz val="11"/></rPr><t xml:space="preserve"> jaźń</t></r></si>
<si><t>Base</t><rPh sb="0" eb="1"><t>Phonetic</t></rPh><phoneticPr fontId="1" type="noConversion"/></si>"#;

const STYLES_BODY: &str = r##"<numFmts count="2"><numFmt numFmtId="44" formatCode="_-* #,##0.00\ &quot;zł&quot;_-;\-* #,##0.00\ &quot;zł&quot;_-;_-* &quot;-&quot;??\ &quot;zł&quot;_-;_-@_-"/><numFmt numFmtId="164" formatCode="[$-415]d\ mmm\ yyyy;@"/></numFmts>
<fonts count="2" x14ac:knownFonts="1"><font><sz val="11"/><color theme="1"/><name val="Calibri"/><family val="2"/><charset val="238"/><scheme val="minor"/></font><font><b/><sz val="16"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font></fonts>
<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor theme="4" tint="-0.249977111117893"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom style="thin"><color auto="1"/></bottom><diagonal/></border></borders>
<cellStyleXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="44" fontId="0" fillId="0" borderId="0" applyFont="0"/></cellStyleXfs>
<cellXfs count="5"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0"><alignment horizontal="center" wrapText="1"/><protection locked="0"/></xf><xf numFmtId="44" fontId="0" fillId="0" borderId="0" xfId="1"/><xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs>
<cellStyles count="2"><cellStyle name="Normal" xfId="0" builtinId="0"/><cellStyle name="Currency" xfId="1" builtinId="4"/></cellStyles>
<dxfs count="1"><dxf><font><color rgb="FF9C0006"/></font><numFmt numFmtId="165" formatCode="yyyy\-mm\-dd"/><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf></dxfs>
<tableStyles count="1" defaultTableStyle="TableStyleMedium2"><tableStyle name="Style A" pivot="0" count="1"><tableStyleElement type="wholeTable" dxfId="0"/></tableStyle></tableStyles>
<extLst><ext uri="{EB79DEF2-80B8-43e5-95BD-54CBDDF9020C}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:slicerStyles defaultSlicerStyle="SlicerStyleLight1"/></ext></extLst></styleSheet>"##;

const TABLE_BODY: &str = r#" id="3" name="TableA" displayName="TableA" ref="B3:E8" totalsRowCount="1" headerRowDxfId="0" dataDxfId="0"><autoFilter ref="B3:E7" xr:uid="{00000000-0009-0000-0100-000001000000}"/><sortState ref="B4:E7"><sortCondition ref="C4:C7"/></sortState>
<tableColumns count="4"><tableColumn id="1" xr3:uid="{00000000-0010-0000-0000-000001000000}" name="Column 1 &amp; more" totalsRowLabel="Outside"/><tableColumn id="2" name="Column_x000a_2 "/><tableColumn id="9" name="Column 3" dataCellStyle="Currency"/><tableColumn id="4" name="Column 4" totalsRowFunction="sum"><calculatedColumnFormula>TableA[[#This Row],[Column 3]]*2</calculatedColumnFormula><totalsRowFormula>SUBTOTAL(109,TableA[Column 4])</totalsRowFormula></tableColumn></tableColumns>
<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/>
<extLst><ext uri="{504A1905-F514-4f6f-8877-14C23A59335A}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:table altTextSummary="Invented"/></ext></extLst></table>"#;

const THEME: &str = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1></a:clrScheme></a:themeElements></a:theme>"#;
const DRAWING: &str = r#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"><xdr:twoCellAnchor><xdr:from><xdr:col>7</xdr:col><xdr:row>4</xdr:row></xdr:from></xdr:twoCellAnchor></xdr:wsDr>"#;
const CHART: &str = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#;

fn excel_like() -> Parts {
    let mut parts = Parts(Vec::new());
    for (path, content) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#.to_string()),
        ("docProps/app.xml", "<Properties/>".into()),
        (WORKBOOK, format!("<workbook {NAMESPACES}>{WORKBOOK_BODY}")),
        (FIRST_SHEET, format!("<worksheet {NAMESPACES}>{SHEET_BODY}")),
        (STYLES, format!("<styleSheet {NAMESPACES}>{STYLES_BODY}")),
        (FIRST_TABLE, format!("<table {NAMESPACES}{TABLE_BODY}")),
        (SHARED_STRINGS, format!(r#"<sst {NAMESPACES} count="9" uniqueCount="7">{STRINGS}</sst>"#)),
        ("xl/theme/theme1.xml", THEME.into()),
        ("xl/drawings/drawing1.xml", DRAWING.into()),
        ("xl/charts/chart1.xml", CHART.into()),
        ("xl/drawings/_rels/drawing1.xml.rels", links(&[("chart", "../charts/chart1.xml".into())])),
        (ROOT_LINKS, links(&[("extended-properties", "docProps/app.xml".into()), ("officeDocument", "/xl/workbook.xml".into())])),
        (
            WORKBOOK_LINKS,
            links(&[
                ("styles", "/xl/styles.xml".into()),
                ("chartsheet", "chartsheets/sheet1.xml".into()),
                ("worksheet", "/xl/worksheets/sheet1.xml".into()),
                ("theme", "theme/theme1.xml".into()),
                ("sharedStrings", "/xl/sharedStrings.xml".into()),
                ("externalLink", "externalLinks/externalLink1.xml".into()),
            ]),
        ),
        (
            FIRST_SHEET_LINKS,
            links(&[
                ("table", "/xl/tables/table1.xml".into()),
                ("drawing", "/xl/drawings/drawing1.xml".into()),
                ("vmlDrawing", "../drawings/vmlDrawing1.vml".into()),
                ("hyperlink", "https://example.com/?a=1&amp;b=2\" TargetMode=\"External".into()),
                ("ctrlProp", "../ctrlProps/ctrlProp1.xml".into()),
            ]),
        ),
    ] {
        let declaration = if content.starts_with("<?xml") { "" } else { "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n" };
        parts.set(path, &format!("{declaration}{content}"));
    }
    parts
}

fn text_cell(value: &str) -> Cell {
    Cell::Text(value.to_string())
}

fn expected_workbook() -> Workbook {
    let header = ["Column 1 & more", "Column\n2 ", "Column 3", "Column 4"].map(text_cell);
    let rows = [
        (4, [text_cell("Zażółć gęślą jaźń"), Cell::Date("2026-01-01".into()), Cell::Number(100.5), Cell::Number(201.0)]),
        (5, [Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty]),
        (6, [text_cell("ab"), Cell::Date("2026-02-28".into()), Cell::Empty, Cell::Error]),
        (7, [text_cell("Base"), Cell::Empty, Cell::Number(100.5), Cell::Boolean(true)]),
    ];
    let table = Table {
        name: "TableA".into(),
        header: Some(Row { number: 3, cells: header.into() }),
        rows: rows.into_iter().map(|(number, cells)| Row { number, cells: cells.into() }).collect(),
    };
    Workbook {
        uses_1904_dates: false,
        sheets: vec![Sheet { name: "Sheet A".into(), tables: vec![table] }, Sheet { name: "Chart A".into(), tables: vec![] }],
    }
}

#[test]
fn features_that_excel_can_add_to_a_file_do_not_change_the_cells() {
    let parts = excel_like();
    assert_eq!(read_workbook(&parts.zip()), Ok(expected_workbook()));

    let mut with_byte_order_marks = parts;
    for (_, content) in &mut with_byte_order_marks.0 {
        content.splice(0..0, "\u{feff}".bytes());
    }
    assert_eq!(read_workbook(&with_byte_order_marks.zip()), Ok(expected_workbook()));
}
