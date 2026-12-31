// The templates of the File page. Each is a short description that the engine turns into a workbook, so
// every total is a real formula and each picture on the File page is drawn from the real result.
const at_ = s => parseRect(s);
const look = (area, patch) => [at_(area), patch];
const heading = (area, dark, more = {}) => look(area, { fill: dark, color: 'FFFFFF', bold: true, valign: 'middle', ...more });
const rows = (n, f) => Array.from({ length: n }, (_, i) => f(i));
const money = { num: 'currency', symbol: '€', decimals: 2 };
const under = (area, color) => look(area, { border: 'bottom', line: { style: 'thin', color } });
const onPage = (landscape, fit) => ({ do: 'page', page: { landscape, paper: 9, margins: [.6, .6, .75, .75], scale: 100, fit, gridlines: false, headings: false, center: true, area: null, title_rows: null, header: '', footer: '', breaks: [] } });
const TEMPLATES = {
  budget: { label: 'Monthly budget', plan: () => ({ sheets: [{
    name: 'Budget', no_grid: true, widths: [24, 170, 104, 104, 104, 28, 170, 110], heights: { 0: 44, 3: 24, 10: 24 },
    blocks: [
      { at: [0, 1], rows: [['Monthly budget']] }, { at: [1, 1], rows: [['Change the planned and actual amounts; everything else follows']] },
      { at: [3, 1], rows: [['Income', 'Planned', 'Actual', 'Difference'], ...[['Salary', 2400, 2400], ['Side work', 300, 420], ['Other', 50, 35]].map((x, i) => [...x.map(String), `=D${i + 5}-C${i + 5}`]), ['Total income', '=SUM(C5:C7)', '=SUM(D5:D7)', '=D8-C8']] },
      { at: [10, 1], rows: [['Expenses', 'Planned', 'Actual', 'Left'], ...[['Rent', 850, 850], ['Food', 420, 465], ['Bills', 190, 178], ['Transport', 90, 74], ['Phone and internet', 45, 45], ['Clothes', 80, 120], ['Going out', 150, 132], ['Savings', 400, 400]].map((x, i) => [...x.map(String), `=C${i + 12}-D${i + 12}`]), ['Total expenses', '=SUM(C12:C19)', '=SUM(D12:D19)', '=C20-D20']] },
      { at: [3, 6], rows: [['Summary', 'Actual'], ['Income', '=D8'], ['Expenses', '=D20'], ['Left this month', '=H5-H6'], ['Share saved', '=IFERROR(D19/D8,0)']] },
    ],
    looks: [look('B1:H1', { bold: true, size: 200, color: '24533A', valign: 'middle' }), look('B2', { color: '5C6B62' }), heading('B4:E4', '2F6B4A'), heading('B11:E11', '2F6B4A'), heading('G4:H4', '24533A'), look('C4:E4', { align: 'right' }), look('C11:E11', { align: 'right' }), look('H4', { align: 'right' }), look('C5:E8', money), look('C12:E20', money), look('H5:H7', money), look('H8', { num: 'percent', decimals: 1 }), under('B5:E7', 'DCE6E0'), under('B12:E19', 'DCE6E0'), look('B8:E8', { bold: true, fill: 'E4EFE8' }), look('B20:E20', { bold: true, fill: 'E4EFE8' }), look('G7:H7', { bold: true, fill: 'E4EFE8' })],
    tasks: [onPage(true, [1, 1]), { do: 'cond', index: null, cond: { areas: [at_('E12:E19')], rule: { kind: 'cell', op: 'lt', a: '0', b: '' }, look: { color: 'B3261E', bold: true }, stop: false } }],
    charts: [{ kind: 'doughnut', title: 'Where the money goes', data: at_('B12:C19'), r: 9, c: 6, dx: 0, dy: 0, w: 280, h: 280, legend: 'bottom', labels: true }],
  }] }) },
  invoice: { label: 'Invoice', plan: () => ({ sheets: [{
    name: 'Invoice', no_grid: true, widths: [24, 300, 72, 104, 112], heights: { 0: 48, 10: 26 },
    blocks: [
      { at: [0, 1], rows: [['Invoice', '', '', 'Your company']] }, { at: [1, 4], rows: [['Street and number'], ['Town, postcode'], ['VAT number']] },
      { at: [2, 1], rows: [['Bill to'], ['Customer name'], ['Customer address']] },
      { at: [6, 1], rows: [['Invoice number', '', '', '2026-001'], ['Date', '', '', '=TODAY()'], ['Pay by', '', '', '=E8+30']] },
      { at: [10, 1], rows: [['Description', 'Quantity', 'Price', 'Amount'], ...[['Design work, hours', 12, 45], ['Printed leaflets', 500, 0.18], ['Delivery', 1, 15]].map((x, i) => [...x.map(String), `=C${i + 12}*D${i + 12}`]), ...rows(5, i => ['', '', '', `=IF(C${i + 15}="","",C${i + 15}*D${i + 15})`])] },
      { at: [20, 3], rows: [['Subtotal', '=SUM(E12:E19)'], ['VAT rate', '21%'], ['VAT', '=E21*E22'], ['Total', '=E21+E23']] }, { at: [25, 1], rows: [['Thank you for your business. Please put the invoice number on your payment.']] },
    ],
    looks: [look('B1', { bold: true, size: 260, color: '1F4E79', valign: 'middle' }), look('E1:E4', { align: 'right' }), look('E1', { bold: true, valign: 'middle' }), look('B3', { color: '5C6570' }), look('B4', { bold: true }), look('E8:E9', { num: 'custom', code: 'd mmm yyyy' }), look('E7:E9', { align: 'right' }), under('B7:E9', 'D5DEE7'), heading('B11:E11', '1F4E79'), look('C11:E11', { align: 'right' }), under('B12:E19', 'D5DEE7'), look('D12:E19', money), look('E21', money), look('E22', { num: 'percent', decimals: 0 }), look('E23:E24', money), look('D24:E24', { bold: true, size: 130, fill: 'DFE9F3' }), look('B26', { color: '5C6570' })],
    tasks: [onPage(false, [1, 1])],
  }] }) },
  schedule: { label: 'Weekly schedule', plan: () => ({ sheets: [{
    name: 'Schedule', no_grid: true, widths: [64, ...Array(7).fill(104)], heights: { 0: 44, 1: 22, 2: 34, ...Object.fromEntries(rows(13, i => [i + 3, 30])) }, freeze: [3, 1],
    blocks: [
      { at: [0, 0], rows: [['Weekly schedule']] }, { at: [1, 0], rows: [['Week of', '=TODAY()-WEEKDAY(TODAY(),2)+1']] },
      { at: [2, 0], rows: [['', '=B2', ...rows(6, i => `=${'BCDEFG'[i]}3+1`)]] }, { at: [3, 0], rows: rows(13, i => [`${i + 8}:00`]) },
      { at: [4, 1], rows: [['Team meeting', '', 'Team meeting'], ['', 'Dentist', '', '', 'Report due']] }, { at: [13, 1], rows: [['Gym', '', 'Gym', '', '', 'Lunch with family']] },
    ],
    looks: [look('A1:H1', { bold: true, size: 200, color: '0B5661', valign: 'middle' }), look('B2', { num: 'custom', code: 'd mmm yyyy', align: 'left' }), look('A2', { color: '55696C' }), heading('A3:H3', '0B5661', { align: 'center' }), look('B3:H3', { num: 'custom', code: 'ddd d mmm' }), look('A4:A16', { num: 'custom', code: 'h:mm', color: '55696C', valign: 'top', align: 'right' }), look('B4:H16', { border: 'all', line: { style: 'thin', color: 'CFDFE1' }, wrap: true, valign: 'top' }), look('G4:H16', { fill: 'F1F6F7' }), look('B5', { fill: 'CDE7EA' }), look('D5', { fill: 'CDE7EA' }), look('C6', { fill: 'F9DFC2' }), look('F6', { fill: 'F6D3DD' }), look('B14', { fill: 'DCEBCF' }), look('D14', { fill: 'DCEBCF' }), look('G14', { fill: 'F9DFC2' })],
    tasks: [onPage(true, [1, 1])],
  }] }) },
  tracker: { label: 'Task tracker', plan: () => ({ sheets: [{
    name: 'Tasks', widths: [260, 110, 104, 96, 92, 96], heights: { 0: 44, 2: 26 }, freeze: [3, 0], no_grid: true,
    blocks: [
      { at: [0, 0], rows: [['Task tracker', '', '', '', 'Done', '=IFERROR(COUNTIF(D4:D33,"Done")/COUNTA(A4:A33),0)']] },
      { at: [2, 0], rows: [['Task', 'Owner', 'Due', 'Status', 'Priority', 'Days left'], ...[['Write the project outline', 'Ana', -4, 'Done', 'High'], ['Collect prices from suppliers', 'Marta', 1, 'In progress', 'High'], ['Book the meeting room', 'Ana', 3, 'Not started', 'Low'], ['Draft the budget', 'Radu', 5, 'In progress', 'Medium'], ['Ask for feedback', 'Ioana', 9, 'Not started', 'Medium'], ['Send the final version', 'Marta', 14, 'Not started', 'High']].map((x, i) => [x[0], x[1], `=TODAY()${x[2] < 0 ? x[2] : '+' + x[2]}`, x[3], x[4], `=IF(D${i + 4}="Done","",C${i + 4}-TODAY())`]), ...rows(24, i => ['', '', '', '', '', `=IF(OR(C${i + 10}="",D${i + 10}="Done"),"",C${i + 10}-TODAY())`])] },
    ],
    looks: [look('A1', { bold: true, size: 200, color: '6B2A52', valign: 'middle' }), look('E1:F1', { valign: 'middle', align: 'right' }), look('F1', { bold: true, size: 140, num: 'percent', decimals: 0 }), heading('A3:F3', '6B2A52'), look('C4:C33', { num: 'custom', code: 'd mmm', align: 'left' }), look('F4:F33', { num: 'general', align: 'right' }), look('F3', { align: 'right' }), under('A4:F33', 'E8DCE4')],
    tasks: [onPage(false, [1, 0]),
      { do: 'check', rect: at_('D4:D33'), check: { areas: [], kind: 'list', op: 'between', a: '"Not started,In progress,Done"', b: '', blank: true, dropdown: true, style: 'stop', title: '', error: '', hint_title: '', hint: '' } },
      { do: 'check', rect: at_('E4:E33'), check: { areas: [], kind: 'list', op: 'between', a: '"High,Medium,Low"', b: '', blank: true, dropdown: true, style: 'stop', title: '', error: '', hint_title: '', hint: '' } },
      ...[['D4:D33', 'Done', 'DCEBCF', '2F5A1E'], ['D4:D33', 'In progress', 'FBE9C2', '6B4A00'], ['E4:E33', 'High', 'F9D5D2', '8C1D18']].map(([a, text, fill, color]) => ({ do: 'cond', index: null, cond: { areas: [at_(a)], rule: { kind: 'cell', op: 'eq', a: `"${text}"`, b: '' }, look: { fill, color }, stop: false } })),
    ],
  }] }) },
  loan: { label: 'Loan calculator', plan: () => ({ sheets: [{
    name: 'Loan', no_grid: true, widths: [24, 170, 116, 116, 116, 124], heights: { 0: 44, 10: 26 },
    blocks: [
      { at: [0, 1], rows: [['Loan calculator']] }, { at: [2, 1], rows: [['Amount borrowed', '12000'], ['Yearly interest rate', '6.5%'], ['Years', '3'], ['First payment', '=EDATE(TODAY(),1)']] },
      { at: [2, 3], rows: [['Monthly payment', '', '=-PMT(C4/12,C5*12,C3)'], ['Number of payments', '', '=C5*12'], ['Total interest', '', '=SUM(D12:D371)'], ['Total cost', '', '=C3+F5']] },
      { at: [10, 1], rows: [['Date', 'Payment', 'Interest', 'Repaid', 'Still owed'], ['=C6', '=F3', '=C3*C4/12', '=C12-D12', '=C3-E12'], ...rows(359, i => { const n = i + 13; return [`=IF(ROW()-11>$F$4,"",EDATE($C$6,ROW()-12))`, `=IF(B${n}="","",$F$3)`, `=IF(B${n}="","",F${n - 1}*$C$4/12)`, `=IF(B${n}="","",C${n}-D${n})`, `=IF(B${n}="","",MAX(0,F${n - 1}-E${n}))`]; })] },
    ],
    looks: [look('B1', { bold: true, size: 200, color: '6A4318', valign: 'middle' }), look('C3:C6', { fill: 'FBF1E2', border: 'all', line: { style: 'thin', color: 'E2CDAE' } }), look('D3:D6', { indent: 1, align: 'left' }), look('C3', money), look('C4', { num: 'percent', decimals: 2 }), look('C6', { num: 'custom', code: 'd mmm yyyy' }), look('F3', { ...money, bold: true, size: 130 }), look('F5:F6', money), under('D3:F6', 'EADCC6'), heading('B11:F11', '6A4318'), look('C11:F11', { align: 'right' }), look('B12:B371', { num: 'custom', code: 'mmm yyyy', align: 'left' }), look('C12:F371', money)],
    tasks: [onPage(false, [1, 0])],
    charts: [{ kind: 'area', title: 'Still owed', data: at_('F11:F48'), r: 1, c: 7, dx: 0, dy: 0, w: 420, h: 240, legend: 'none' }],
  }] }) },
  grades: { label: 'Grade book', plan: () => ({ sheets: [{
    name: 'Grades', widths: [180, 76, 76, 76, 76, 84, 72, 72], heights: { 0: 44, 3: 26 }, freeze: [4, 0], no_grid: true,
    blocks: [
      { at: [0, 0], rows: [['Grade book']] }, { at: [2, 0], rows: [['Weight', '20%', '20%', '25%', '35%', '=SUM(B3:E3)']] },
      { at: [3, 0], rows: [['Student', 'Test 1', 'Test 2', 'Project', 'Exam', 'Average', 'Grade', 'Rank'], ...[['Andrei Popa', 82, 74, 91, 78], ['Bianca Ene', 95, 88, 93, 90], ['Cristian Dinu', 61, 70, 66, 58], ['Daria Stan', 77, 85, 80, 84], ['Elena Marin', 90, 92, 97, 94], ['Florin Toma', 48, 55, 71, 52], ['Gabriela Rusu', 73, 69, 84, 76], ['Horia Neagu', 66, 81, 75, 70]].map((x, i) => { const n = i + 5; return [...x.map(String), `=SUMPRODUCT($B$3:$E$3,B${n}:E${n})`, `=IFS(F${n}>=90,"A",F${n}>=80,"B",F${n}>=70,"C",F${n}>=60,"D",TRUE,"F")`, `=RANK(F${n},$F$5:$F$12)`]; }), ['Class average', ...'BCDEF'.split('').map(c => `=AVERAGE(${c}5:${c}12)`)], ['Highest', ...'BCDEF'.split('').map(c => `=MAX(${c}5:${c}12)`)], ['Lowest', ...'BCDEF'.split('').map(c => `=MIN(${c}5:${c}12)`)]] },
    ],
    looks: [look('A1', { bold: true, size: 200, color: '34397A', valign: 'middle' }), look('B3:F3', { num: 'percent', decimals: 0 }), look('A3:F3', { color: '5B5E7A' }), heading('A4:H4', '34397A'), look('B4:H4', { align: 'center' }), look('B5:H12', { align: 'center' }), look('B13:F15', { align: 'center', num: 'number', decimals: 1 }), look('F5:F12', { num: 'number', decimals: 1, bold: true }), under('A5:H12', 'DDDEEC'), look('A13:H15', { fill: 'ECEDF6' }), look('A13:F13', { bold: true })],
    tasks: [onPage(true, [1, 1]), { do: 'cond', index: null, cond: { areas: [at_('B5:E12')], rule: { kind: 'scale', colors: ['F6C9C4', 'FFFFFF', 'BFE3CB'] }, look: {}, stop: false } }],
    charts: [{ kind: 'column', title: 'Results by student', data: at_('A4:E12'), r: 16, c: 0, dx: 8, dy: 0, w: 640, h: 260 }],
  }] }) },
};

/** A small picture of a plan, drawn by the same code that draws the sheet. */
function miniature(plan) {
  const host = h('div', { class: 'mini' });
  invoke('preview', { plan }).then(view => {
    const inner = div(''), layer = div('cells'), drawn = div('charts'), scale = .24;
    withSheet(view, 1, () => {
      drawCells(layer, { r0: 0, c0: 0, r1: 40, c1: 16 }, true);
      for (const { chart, data } of info.charts) { const d = place(div('chart'), left[chart.c] + chart.dx, topOf(chart.r) + chart.dy, chart.w, chart.h); drawChart(d, chart, data, chart.w, chart.h); drawn.append(d); }
      if (!info.no_grid) { const l = div('lines'); gridLines(l, { r0: 0, c0: 0, r1: 40, c1: 12 }); inner.append(l); }
    });
    inner.append(layer, drawn); inner.style.transform = `scale(${scale})`;
    host.append(inner);
  }).catch(e => host.append(String(e)));
  return host;
}
/** Runs a drawing function with another sheet's contents and zoom, then puts everything back. */
function withSheet(view, zoom, draw) {
  const old = [info, cells, Z, hiddenSet, hiddenCols, left, formulas, content.style.width, content.style.height];
  try {
    Z = zoom; left = new Float64Array(COLS + 1); setInfo(view.info);
    cells = new Map(view.cells.map(c => [key(c.r, c.c), c]));
    return draw();
  } finally {
    Z = old[2]; cells = old[1]; left = old[5]; formulas = old[6]; setInfo(old[0]);
  }
}
