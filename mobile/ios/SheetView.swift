// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI

/// The mobile bridge pages through at most 80 populated cells at a time.
/// A distant cell like XFD1048576 must never allocate all intervening rows.
struct SheetView: View {
  let items: [Payload]
  let labels: [String: String]
  let canInsert: Bool
  let select: (Payload) -> Void
  struct Matrix {
    var columns = Set<String>()
    var rows = Set<String>()
    var cells: [String: Payload] = [:]
    mutating func add(_ item: Payload) {
      let key = (item["label"] as? String ?? "").uppercased()
      let col = String(key.prefix(while: { $0.isLetter }))
      let row = String(key.dropFirst(col.count))
      columns.insert(col)
      rows.insert(row)
      cells[key] = item
    }
  }
  var matrices: [String: Matrix] {
    var result: [String: Matrix] = [:]
    for row in items {
      result[row["part"] as? String ?? "", default: Matrix()].add(row)
    }
    return result
  }
  func table(_ grid: Matrix, part: String) -> some View {
    let cols = grid.columns.union(canInsert ? ["A", "B", "C", "D", "E"] : []).sorted {
      ($0.count, $0) < ($1.count, $1)
    }
    let rows = grid.rows.union(canInsert ? (1...12).map(String.init) : []).sorted {
      (Int($0) ?? 0) < (Int($1) ?? 0)
    }
    return ScrollView(.horizontal) {
      Grid(horizontalSpacing: 1, verticalSpacing: 1) {
        GridRow {
          header("", 46)
          ForEach(cols, id: \.self) { header($0, 122) }
        }
        ForEach(rows, id: \.self) { row in
          GridRow {
            header(row, 46)
            ForEach(cols, id: \.self) { col in
              let item = grid.cells[col + row]
              Button {
                if let item {
                  select(item)
                } else if canInsert {
                  select(["id": 100000, "label": col + row, "part": part, "kind": "text"])
                }
              } label: {
                Text(item?["text"] as? String ?? "")
                  .font(.subheadline.monospacedDigit()).lineLimit(1)
                  .foregroundStyle(
                    item?["kind"] as? String == "formula" ? Color.blue : Color.primary
                  )
                  .frame(
                    width: 102, height: 43,
                    alignment: item?["kind"] as? String == "number" ? .trailing : .leading
                  )
                  .padding(.horizontal, 10).background(Color(uiColor: .systemBackground))
              }.buttonStyle(.plain).disabled(
                item == nil ? !canInsert : item?["editable"] as? Bool != true
              )
              .accessibilityLabel(col + row + " " + (item?["text"] as? String ?? ""))
            }
          }
        }
      }.background(Color(uiColor: .separator).opacity(0.4))
    }.clipShape(.rect(cornerRadius: 12))
  }
  func header(_ text: String, _ width: CGFloat) -> some View {
    Text(text).font(.caption.monospaced().bold()).foregroundStyle(.green)
      .frame(width: width, height: 43).background(Color(uiColor: .secondarySystemBackground))
  }
  var body: some View {
    let data = matrices
    let order = items.compactMap { $0["part"] as? String }.reduce(into: [String]()) {
      if !$0.contains($1) { $0.append($1) }
    }
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 12) {
        ForEach(order, id: \.self) { part in
          Label(labels[part] ?? part, systemImage: "tablecells").font(.headline)
          if let matrix = data[part] { table(matrix, part: part) }
        }
      }.padding()
    }
  }
}
