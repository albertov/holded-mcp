// XLSX generation — writes LSI workbook with 3 sheets.

use rust_decimal::Decimal;
use rust_xlsxwriter::Workbook;

use crate::date::IsoDate;
use crate::lsi::LsiError;
use crate::lsi::types::{
    BienesInversionRow, ExpedidasRow, GenerateLsiParams, LsiData, RecibidasRow,
};

/// Format a Decimal for LSI output: comma decimal separator, 2dp, no thousands.
/// Example: 66325.12 → "66325,12"
pub fn format_decimal_es(d: Decimal) -> String {
    let rounded = d.round_dp(2);
    let s = format!("{:.2}", rounded);
    s.replace('.', ",")
}

/// Format a unix timestamp as dd/mm/yyyy using Holded timezone.
pub fn format_date_es(timestamp: i64) -> String {
    match IsoDate::from_timestamp(timestamp) {
        Some(date) => {
            let d = date.0;
            format!("{:02}/{:02}/{:04}", d.day(), d.month(), d.year())
        }
        None => String::new(),
    }
}

use chrono::Datelike;

/// Write the EXPEDIDAS_INGRESOS sheet.
///
/// Metadata: J1=title, I2=year, I3=NIF, I4=book-type, I5=name
/// Headers: rows 7-8. Data: from row 9. Columns A-AJ (36 cols).
/// Book-type code = U.
pub fn write_expedidas_sheet(
    workbook: &mut Workbook,
    params: &GenerateLsiParams,
    rows: &[ExpedidasRow],
) -> Result<(), LsiError> {
    let sheet = workbook.add_worksheet();
    sheet.set_name("EXPEDIDAS_INGRESOS")?;

    // -- Metadata (matching template cell positions) --
    let title = format!(
        "LIBRO REGISTRO FACTURAS EXPEDIDAS Y LIBRO REGISTRO DE VENTAS E INGRESOS (Nombre del fichero: {}{}U@{})",
        params.fiscal_year, params.nif, params.name
    );
    sheet.write_string(0, 9, &title)?; // J1
    sheet.write_string(1, 8, &format!("Ejercicio: {}", params.fiscal_year))?; // I2
    sheet.write_string(2, 8, &format!("NIF: {}", params.nif))?; // I3
    sheet.write_string(3, 8, "U (Unificado de Facturas Emitidas -IVA- y de Ventas e Ingresos -IRPF-); E (Facturas Emitidas -IVA-); I (Ventas e Ingresos -IRPF-)")?; // I4
    sheet.write_string(4, 8, &format!("NOMBRE O RAZÓN SOCIAL: {}", params.name))?; // I5

    // -- Headers (rows 7-8, 0-indexed: 6-7) --
    let headers_r7 = [
        "Ejercicio",
        "Periodo",
        "Código",
        "Tipo",
        "Grupo o Epígrafe del IAE",
        "Tipo de Factura",
        "Concepto de Ingreso",
        "Ingreso Computable",
        "Clave de Operación",
        "Fecha de Expedición",
        "Serie",
        "Número",
        "Número-Final",
        "NIF Tipo",
        "NIF Código País",
        "NIF Identificación",
        "Nombre",
        "Referencia Externa",
        "Calificación de la Operación",
        "Operación Exenta",
        "Total Factura",
        "Base Imponible",
        "Tipo de IVA",
        "Cuota IVA",
        "Tipo de Recargo Equivalencia",
        "Cuota Recargo Equivalencia",
        "Base Imponible a Coste",
        "Tipo Compensación Agrícola",
        "Cuota Compensación Agrícola",
        "Tipo Retención del IRPF",
        "Importe Retenido del IRPF",
        "Fecha Operación",
        "Clave de Bien",
        "Acuerdo Facturación",
        "Referencia Catastral",
        "Situación del Inmueble",
    ];
    for (col, header) in headers_r7.iter().enumerate() {
        sheet.write_string(6, col as u16, *header)?;
    }

    // -- Data rows from row 9 (0-indexed: 8) --
    for (i, row) in rows.iter().enumerate() {
        let r = (i + 8) as u32;
        // A: Ejercicio
        sheet.write_string(r, 0, &row.year.to_string())?;
        // B: Periodo
        sheet.write_string(r, 1, row.quarter.label())?;
        // C: Código
        sheet.write_string(r, 2, &row.activity_code)?;
        // D: Tipo
        sheet.write_string(r, 3, &row.activity_type)?;
        // E: Grupo o Epígrafe del IAE
        sheet.write_string(r, 4, &row.activity_iae)?;
        // F: Tipo de Factura
        sheet.write_string(r, 5, row.invoice_type.code())?;
        // G: Concepto de Ingreso
        sheet.write_string(r, 6, &row.concepto_ingreso)?;
        // H: Ingreso Computable
        sheet.write_string(r, 7, &format_decimal_es(row.ingreso_computable))?;
        // I: Clave de Operación
        sheet.write_string(r, 8, row.operation_key.code())?;
        // J: Fecha de Expedición
        sheet.write_string(r, 9, &format_date_es(row.fecha_expedicion))?;
        // K: Serie
        sheet.write_string(r, 10, &row.serie)?;
        // L: Número
        sheet.write_string(r, 11, &row.numero)?;
        // M: Número-Final
        sheet.write_string(r, 12, &row.numero_final)?;
        // N: NIF Tipo
        sheet.write_string(r, 13, row.nif_tipo.as_deref().unwrap_or(""))?;
        // O: NIF Código País
        sheet.write_string(r, 14, &row.nif_pais)?;
        // P: NIF Identificación
        sheet.write_string(r, 15, &row.nif_identificacion)?;
        // Q: Nombre
        sheet.write_string(r, 16, &row.nombre)?;
        // R: Referencia Externa
        sheet.write_string(r, 17, &row.referencia_externa)?;
        // S: Calificación de la Operación
        sheet.write_string(r, 18, row.calificacion.map(|q| q.code()).unwrap_or(""))?;
        // T: Operación Exenta
        sheet.write_string(r, 19, row.operacion_exenta.map(|e| e.code()).unwrap_or(""))?;
        // U: Total Factura
        sheet.write_string(r, 20, &format_decimal_es(row.total_factura))?;
        // V: Base Imponible
        sheet.write_string(r, 21, &format_decimal_es(row.tax.base))?;
        // W: Tipo de IVA
        sheet.write_string(r, 22, &format_decimal_es(row.tax.iva_rate))?;
        // X: Cuota IVA
        sheet.write_string(r, 23, &format_decimal_es(row.tax.iva_quota))?;
        // Y: Tipo de Recargo Equivalencia
        sheet.write_string(r, 24, &format_decimal_es(row.tax.recargo_rate))?;
        // Z: Cuota Recargo Equivalencia
        sheet.write_string(r, 25, &format_decimal_es(row.tax.recargo_quota))?;
        // AA: Base Imponible a Coste (empty)
        sheet.write_string(r, 26, "")?;
        // AB: Tipo Compensación Agrícola (empty)
        sheet.write_string(r, 27, "")?;
        // AC: Cuota Compensación Agrícola (empty)
        sheet.write_string(r, 28, "")?;
        // AD: Tipo Retención del IRPF
        if let Some(ref ret) = row.retention {
            sheet.write_string(r, 29, &format_decimal_es(ret.rate))?;
            // AE: Importe Retenido del IRPF
            sheet.write_string(r, 30, &format_decimal_es(ret.amount))?;
        } else {
            sheet.write_string(r, 29, "")?;
            sheet.write_string(r, 30, "")?;
        }
        // AF-AJ: remaining columns (empty)
        for col in 31..=35u16 {
            sheet.write_string(r, col, "")?;
        }
    }

    Ok(())
}

/// Write the RECIBIDAS_GASTOS sheet.
///
/// Metadata: J1=title, I2=year, I3=NIF, I4=book-type, I5=name
/// Headers: rows 7-8. Data: from row 9. Columns A-AP (42 cols).
/// Book-type code = V.
/// Note: factura ID is single col K, no Calificación/Operación Exenta columns.
pub fn write_recibidas_sheet(
    workbook: &mut Workbook,
    params: &GenerateLsiParams,
    rows: &[RecibidasRow],
) -> Result<(), LsiError> {
    let sheet = workbook.add_worksheet();
    sheet.set_name("RECIBIDAS_GASTOS")?;

    // -- Metadata --
    let title = format!(
        "LIBRO REGISTRO FACTURAS RECIBIDAS Y LIBRO REGISTRO DE COMPRAS Y GASTOS (Nombre del fichero: {}{}V@{})",
        params.fiscal_year, params.nif, params.name
    );
    sheet.write_string(0, 9, &title)?; // J1
    sheet.write_string(1, 8, &format!("Ejercicio: {}", params.fiscal_year))?; // I2
    sheet.write_string(2, 8, &format!("NIF: {}", params.nif))?; // I3
    sheet.write_string(3, 8, "V (Unificado de Facturas Recibidas -IVA- y de Compras y Gastos -IRPF-); R (Facturas Recibidas -IVA-); G (Compras y Gastos -IRPF-)")?; // I4
    sheet.write_string(4, 8, &format!("NOMBRE O RAZÓN SOCIAL: {}", params.name))?; // I5

    // -- Headers --
    let headers = [
        "Ejercicio",
        "Periodo",
        "Código",
        "Tipo",
        "Grupo o Epígrafe del IAE",
        "Tipo de Factura",
        "Concepto de Gasto",
        "Gasto Deducible",
        "Clave de Operación",
        "Fecha de Expedición",
        "Identificación Factura",
        "Número-Final",
        "Fecha Recepción",
        "Número Recepción",
        "NIF Tipo",
        "NIF Código País",
        "NIF Identificación",
        "Nombre",
        "Referencia Externa",
        "Base Imponible",
        "Tipo de IVA",
        "Cuota IVA Soportado",
        "Tipo de Recargo Equivalencia",
        "Cuota Recargo Equivalencia",
        "Cuota Deducible",
        "Total Factura",
        "Base Imponible a Coste",
        "Tipo Compensación Agrícola",
        "Cuota Compensación Agrícola",
        "Tipo Retención del IRPF",
        "Importe Retenido del IRPF",
        "Fecha Operación",
        "Bien de Inversión",
        "Clave de Bien",
        "Deducible Ulterior Regularización",
        "ISP",
        "Prorrata Anual Definitiva",
        "Cuota Regularización Anual",
        "Factura Simplificada Art.7.2 y 7.3",
        "Documento Rectificativo Art.80",
        "Registro Acuerdo Facturación",
        "Tributación Destino",
    ];
    for (col, header) in headers.iter().enumerate() {
        sheet.write_string(6, col as u16, *header)?;
    }

    // -- Data rows from row 9 (0-indexed: 8) --
    for (i, row) in rows.iter().enumerate() {
        let r = (i + 8) as u32;
        // A: Ejercicio
        sheet.write_string(r, 0, &row.year.to_string())?;
        // B: Periodo
        sheet.write_string(r, 1, row.quarter.label())?;
        // C-E: Activity
        sheet.write_string(r, 2, &row.activity_code)?;
        sheet.write_string(r, 3, &row.activity_type)?;
        sheet.write_string(r, 4, &row.activity_iae)?;
        // F: Tipo de Factura
        sheet.write_string(r, 5, row.invoice_type.code())?;
        // G: Concepto de Gasto
        sheet.write_string(r, 6, &row.concepto_gasto)?;
        // H: Gasto Deducible
        sheet.write_string(r, 7, &format_decimal_es(row.gasto_deducible))?;
        // I: Clave de Operación
        sheet.write_string(r, 8, row.operation_key.code())?;
        // J: Fecha de Expedición
        sheet.write_string(r, 9, &format_date_es(row.fecha_expedicion))?;
        // K: Identificación Factura (single combined column)
        sheet.write_string(r, 10, &row.factura_id)?;
        // L: Número-Final
        sheet.write_string(r, 11, &row.numero_final)?;
        // M: Fecha Recepción
        sheet.write_string(r, 12, &format_date_es(row.fecha_recepcion))?;
        // N: Número Recepción
        sheet.write_string(r, 13, &row.numero_recepcion.to_string())?;
        // O: NIF Tipo
        sheet.write_string(r, 14, row.nif_tipo.as_deref().unwrap_or(""))?;
        // P: NIF Código País
        sheet.write_string(r, 15, &row.nif_pais)?;
        // Q: NIF Identificación
        sheet.write_string(r, 16, &row.nif_identificacion)?;
        // R: Nombre
        sheet.write_string(r, 17, &row.nombre)?;
        // S: Referencia Externa
        sheet.write_string(r, 18, &row.referencia_externa)?;
        // T: Base Imponible
        sheet.write_string(r, 19, &format_decimal_es(row.tax.base))?;
        // U: Tipo de IVA
        sheet.write_string(r, 20, &format_decimal_es(row.tax.iva_rate))?;
        // V: Cuota IVA Soportado
        sheet.write_string(r, 21, &format_decimal_es(row.tax.iva_quota))?;
        // W: Tipo de Recargo
        sheet.write_string(r, 22, &format_decimal_es(row.tax.recargo_rate))?;
        // X: Cuota Recargo
        sheet.write_string(r, 23, &format_decimal_es(row.tax.recargo_quota))?;
        // Y: Cuota Deducible
        sheet.write_string(r, 24, &format_decimal_es(row.cuota_deducible))?;
        // Z: Total Factura
        sheet.write_string(r, 25, &format_decimal_es(row.total_factura))?;
        // AA: Base Imponible a Coste (empty)
        sheet.write_string(r, 26, "")?;
        // AB-AC: Compensación Agrícola (empty)
        sheet.write_string(r, 27, "")?;
        sheet.write_string(r, 28, "")?;
        // AD: Tipo Retención
        if let Some(ref ret) = row.retention {
            sheet.write_string(r, 29, &format_decimal_es(ret.rate))?;
            // AE: Importe Retenido
            sheet.write_string(r, 30, &format_decimal_es(ret.amount))?;
        } else {
            sheet.write_string(r, 29, "")?;
            sheet.write_string(r, 30, "")?;
        }
        // AF: Fecha Operación (empty)
        sheet.write_string(r, 31, "")?;
        // AG: Bien de Inversión
        sheet.write_string(r, 32, if row.bien_inversion { "X" } else { "" })?;
        // AH-AP: remaining columns (empty)
        for col in 33..=41u16 {
            sheet.write_string(r, col, "")?;
        }
    }

    Ok(())
}

/// Write the BIENES-INVERSIÓN sheet.
///
/// Metadata: K1=title, K2=year, K3=NIF, K4=book-type, K5=name
/// Headers: rows 7-8. Data: from row 9. Columns A-AN (40 cols).
/// Book-type code = W.
/// Only identification/fiscal columns populated; amortization/prorrata/baja blank.
pub fn write_bienes_inversion_sheet(
    workbook: &mut Workbook,
    params: &GenerateLsiParams,
    rows: &[BienesInversionRow],
) -> Result<(), LsiError> {
    let sheet = workbook.add_worksheet();
    sheet.set_name("BIENES-INVERSIÓN")?;

    // -- Metadata (K column = col 10) --
    let title = format!(
        "LIBRO REGISTRO DE BIENES DE INVERSIÓN (Nombre del fichero: {}{}W@{})",
        params.fiscal_year, params.nif, params.name
    );
    sheet.write_string(0, 10, &title)?; // K1
    sheet.write_string(1, 10, &format!("Ejercicio: {}", params.fiscal_year))?; // K2
    sheet.write_string(2, 10, &format!("NIF: {}", params.nif))?; // K3
    sheet.write_string(3, 10, "W (Unificado de Bienes de Inversión del IVA y del IRPF); S (Bienes de Inversión del IVA); B (Bienes de Inversión del IRPF)")?; // K4
    sheet.write_string(4, 10, &format!("NOMBRE O RAZÓN SOCIAL: {}", params.name))?; // K5

    // -- Headers --
    let headers = [
        "Ejercicio",
        "Periodo",
        "Código",
        "Tipo",
        "Grupo o Epígrafe del IAE",
        "Tipo de Bien",
        "Descripción del Bien",
        "Referencia Catastral",
        "Situación del Inmueble",
        // J-Q: Amortization columns (blank)
        "Fecha Inicio Utilización",
        "Clave Amortización",
        "Porcentaje Amortización",
        "Importe Amortización",
        "Límite Amortización",
        "Valor Fiscal Inicio",
        "Mejoras Incorporadas",
        "Amortización Acumulada",
        "Valor Fiscal Final",
        // R: Fecha Expedición
        "Fecha Expedición Factura",
        // S-T: Factura ID
        "Identificación Factura",
        "Número-Final",
        // U-V: empty
        "Fecha Recepción",
        "Número Recepción",
        // W-Y: NIF
        "NIF Tipo",
        "NIF Código País",
        "NIF Identificación",
        // Z: Nombre
        "Nombre Expedidor",
        // AA: Base Imponible
        "Base Imponible",
        // AB: Tipo de IVA
        "Tipo de IVA",
        // AC onwards: Prorrata, Regularización, Baja
        "Prorrata Anual Definitiva Año n",
        "Prorrata Anual Definitiva Año n+1",
        "Regularización Año 1",
        "Regularización Año 2",
        "Regularización Año 3",
        "Fecha Baja",
        "Motivo Baja",
        "Cuota Última Regularización",
        "Entrega Exenta",
    ];
    for (col, header) in headers.iter().enumerate() {
        sheet.write_string(6, col as u16, *header)?;
    }

    // -- Data rows --
    for (i, row) in rows.iter().enumerate() {
        let r = (i + 8) as u32;
        // A: Ejercicio
        sheet.write_string(r, 0, &row.year.to_string())?;
        // B: Periodo (always 4T for annual)
        sheet.write_string(r, 1, row.quarter.label())?;
        // C-E: Activity
        sheet.write_string(r, 2, &row.activity_code)?;
        sheet.write_string(r, 3, &row.activity_type)?;
        sheet.write_string(r, 4, &row.activity_iae)?;
        // F: Tipo de Bien
        sheet.write_string(r, 5, &row.tipo_bien)?;
        // G-I: Description fields (blank — Holded doesn't provide)
        for col in 6..=8u16 {
            sheet.write_string(r, col, "")?;
        }
        // J-Q: Amortization (blank)
        for col in 9..=17u16 {
            sheet.write_string(r, col, "")?;
        }
        // R: Fecha Expedición
        sheet.write_string(r, 17, &format_date_es(row.fecha_expedicion))?;
        // S: Factura ID
        sheet.write_string(r, 18, &row.factura_id)?;
        // T: Número-Final
        sheet.write_string(r, 19, &row.numero_final)?;
        // U-V: empty (Fecha/Número Recepción)
        sheet.write_string(r, 20, "")?;
        sheet.write_string(r, 21, "")?;
        // W: NIF Tipo
        sheet.write_string(r, 22, row.nif_tipo.as_deref().unwrap_or(""))?;
        // X: NIF Código País
        sheet.write_string(r, 23, &row.nif_pais)?;
        // Y: NIF Identificación
        sheet.write_string(r, 24, &row.nif_identificacion)?;
        // Z: Nombre
        sheet.write_string(r, 25, &row.nombre)?;
        // AA: Base Imponible
        sheet.write_string(r, 26, &format_decimal_es(row.base_imponible))?;
        // AB: Tipo de IVA
        sheet.write_string(r, 27, &format_decimal_es(row.tipo_iva))?;
        // AC-AN: Prorrata, Regularización, Baja (blank)
        for col in 28..=39u16 {
            sheet.write_string(r, col, "")?;
        }
    }

    Ok(())
}

/// Generate the complete LSI XLSX workbook and return it as bytes.
pub fn generate_xlsx(data: &LsiData) -> Result<Vec<u8>, LsiError> {
    let mut workbook = Workbook::new();

    write_expedidas_sheet(&mut workbook, &data.params, &data.expedidas)?;
    write_recibidas_sheet(&mut workbook, &data.params, &data.recibidas)?;
    write_bienes_inversion_sheet(&mut workbook, &data.params, &data.bienes_inversion)?;

    let bytes = workbook.save_to_buffer()?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    // -- format_decimal_es --

    #[test]
    fn format_positive() {
        assert_eq!(format_decimal_es(Decimal::new(6632512, 2)), "66325,12");
    }

    #[test]
    fn format_negative() {
        assert_eq!(format_decimal_es(Decimal::new(-50236, 2)), "-502,36");
    }

    #[test]
    fn format_zero() {
        assert_eq!(format_decimal_es(Decimal::ZERO), "0,00");
    }

    #[test]
    fn format_large() {
        assert_eq!(format_decimal_es(Decimal::new(123456789, 2)), "1234567,89");
    }

    #[test]
    fn format_rounds_to_2dp() {
        // 12.345 → 12,34 (banker's rounding: round half to even)
        assert_eq!(format_decimal_es(Decimal::new(12345, 3)), "12,34");
        // 12.355 → 12,36 (rounds up to even)
        assert_eq!(format_decimal_es(Decimal::new(12355, 3)), "12,36");
    }

    // -- format_date_es --

    #[test]
    fn format_date_may_2025() {
        // 2025-05-02 midnight Madrid (CEST, UTC+2) = 2025-05-01T22:00:00Z = 1746136800
        let ts = IsoDate::parse("2025-05-02").unwrap().to_timestamp();
        assert_eq!(format_date_es(ts), "02/05/2025");
    }

    #[test]
    fn format_date_jan_1() {
        let ts = IsoDate::parse("2025-01-01").unwrap().to_timestamp();
        assert_eq!(format_date_es(ts), "01/01/2025");
    }

    #[test]
    fn format_date_dec_31() {
        let ts = IsoDate::parse("2025-12-31").unwrap().to_timestamp();
        assert_eq!(format_date_es(ts), "31/12/2025");
    }

    // -- generate_xlsx --

    #[test]
    fn xlsx_has_correct_sheets() {
        use crate::lsi::types::{GenerateLsiParams, LsiData};

        let data = LsiData {
            params: GenerateLsiParams {
                fiscal_year: 2025,
                nif: "12345678Z".to_string(),
                name: "GARCIA LOPEZ, JUAN".to_string(),
                activity_code: "A".to_string(),
                activity_type: "05".to_string(),
                activity_iae: "8431".to_string(),
            },
            expedidas: vec![],
            recibidas: vec![],
            bienes_inversion: vec![],
            pdf_jobs: vec![],
            skipped_documents: vec![],
        };

        let bytes = generate_xlsx(&data).expect("should generate XLSX");
        assert!(!bytes.is_empty(), "XLSX should not be empty");

        // Verify we can read it back (basic sanity — the bytes are a valid zip/xlsx)
        // The XLSX format is a zip file, so check the magic bytes
        assert_eq!(&bytes[0..2], b"PK", "XLSX should start with PK (zip)");
    }
}
