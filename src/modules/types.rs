pub struct AST {
    with: Option<Vec<With>>,
    type_ast: String,
    options: Option<Vec<Options>>,
    distinct: Option<bool>,
    columns: Vec<Column>,
    from: Option<Vec<Column>>,
    wheres: Option<Vec<Wheres>>,
    groupby: Option<Vec<OrderBy>>,
    having: Option<Vec<Having>>,
    orderby: Option<Vec<GroupBy>>,
    limit: Option<Limit>,
}

pub struct With {}

pub struct Options {}

pub struct From {}

pub struct Column {}

pub struct Wheres {}

pub struct OrderBy {}

pub struct GroupBy {}

pub struct Limit {}

pub struct Having {}

