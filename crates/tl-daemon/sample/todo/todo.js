export function addTodo(todos, title) {
  const clean = title.trim();
  if (!clean) return todos;
  return [...todos, { title: clean }];
}
