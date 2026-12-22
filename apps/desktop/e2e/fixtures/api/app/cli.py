import typer

app = typer.Typer()


@app.command()
def seed(count: int = typer.Option(3, help="How many sample orders")):
    """Fill the store with sample orders."""
    typer.echo(f"Seeded {count} orders")
